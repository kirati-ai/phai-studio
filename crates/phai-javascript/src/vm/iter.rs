//! Iterators (7.4) for the interpreter: GetIterator, IteratorStepValue, IteratorClose on the
//! records the bytecode keeps on its stack, and the Array and String Iterators (23.1.5, 22.1.5)
//! the built-ins hand out.
//!
//! A record left on the stack when a throw unwinds past it is closed then (IteratorClose with a
//! throw completion: its errors are dropped); one popped by a break, continue or return is closed
//! with a normal completion (its errors are thrown). A record whose `next` threw or finished is
//! marked done and never closed.

use super::function::{ArrayIter, IterRecord};
use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::ObjRef;
use crate::runtime::object::ObjectKind;
use crate::runtime::value::{PropertyKey, Value};

impl Agent {
    /// GetIterator(obj, sync) (7.4.3) as a record object.
    pub(crate) fn get_iterator(&mut self, v: Value) -> JsResult<ObjRef> {
        let key = PropertyKey::Symbol(self.symbols.iterator);
        if v.is_nullish() {
            return Err(self.type_error("undefined or null is not iterable"));
        }
        let method = self.get_v(v, key)?;
        if !self.is_callable(method) {
            return Err(self.type_error("object is not iterable"));
        }
        self.get_iterator_from_method(v, method)
    }

    /// GetIteratorFromMethod (7.4.2) as a record object.
    pub(crate) fn get_iterator_from_method(&mut self, v: Value, method: Value) -> JsResult<ObjRef> {
        let iterator = self.call(method, v, &[])?;
        if !matches!(iterator, Value::Object(_)) {
            return Err(self.type_error("Result of the Symbol.iterator method is not an object"));
        }
        let kn = self.heap.key("next");
        let next = self.get_v(iterator, kn)?;
        Ok(self.new_object_of(None, ObjectKind::IterRecord(IterRecord { iterator, next, done: false })))
    }

    /// GetIterator(obj, async) (7.4.3): a sync iterator is wrapped by
    /// CreateAsyncFromSyncIterator (27.1.6.1).
    pub(crate) fn get_async_iterator(&mut self, v: Value) -> JsResult<ObjRef> {
        if v.is_nullish() {
            return Err(self.type_error("undefined or null is not async iterable"));
        }
        let key = PropertyKey::Symbol(self.symbols.async_iterator);
        let method = self.get_v(v, key)?;
        if method.is_nullish() {
            let sync = self.get_iterator(v)?;
            let p = self.intrinsics.async_from_sync_iterator_prototype;
            let o = self.new_object_of(Some(p), ObjectKind::AsyncFromSync(sync));
            let kn = self.heap.key("next");
            let next = self.get_prop(p, kn)?;
            return Ok(self.new_object_of(None, ObjectKind::IterRecord(IterRecord { iterator: Value::Object(o), next, done: false })));
        }
        if !self.is_callable(method) {
            return Err(self.type_error("Symbol.asyncIterator is not a function"));
        }
        let iterator = self.call(method, v, &[])?;
        if !matches!(iterator, Value::Object(_)) {
            return Err(self.type_error("Result of the Symbol.asyncIterator method is not an object"));
        }
        let kn = self.heap.key("next");
        let next = self.get_v(iterator, kn)?;
        Ok(self.new_object_of(None, ObjectKind::IterRecord(IterRecord { iterator, next, done: false })))
    }

    fn record(&self, r: ObjRef) -> (Value, Value, bool) {
        match &self.heap.obj(r).kind {
            ObjectKind::IterRecord(x) => (x.iterator, x.next, x.done),
            _ => panic!("not an iterator record"),
        }
    }

    fn set_done(&mut self, r: ObjRef) {
        if let ObjectKind::IterRecord(x) = &mut self.heap.obj_mut(r).kind {
            x.done = true;
        }
    }

    pub(crate) fn is_open_record(&self, v: Value) -> Option<ObjRef> {
        match v {
            Value::Object(o) => match &self.heap.obj(o).kind {
                ObjectKind::IterRecord(x) if !x.done => Some(o),
                _ => None,
            },
            _ => None,
        }
    }

    /// An Iterator Record (7.4.1) as an object: GetIteratorDirect's (27.1.3.2.x) when `next`
    /// was read from the iterator.
    pub(crate) fn new_iter_record(&mut self, iterator: Value, next: Value) -> ObjRef {
        self.new_object_of(None, ObjectKind::IterRecord(IterRecord { iterator, next, done: false }))
    }

    /// IteratorStep (7.4.9): whether there was a result that is not done (its value unread).
    pub(crate) fn iterator_step(&mut self, r: ObjRef) -> JsResult<bool> {
        let (iterator, next, done) = self.record(r);
        if done {
            return Ok(false);
        }
        let result = (|| {
            let res = self.call(next, iterator, &[])?;
            let Value::Object(res) = res else {
                return Err(self.type_error("Iterator result is not an object"));
            };
            let kd = self.heap.key("done");
            let d = self.get_prop(res, kd)?;
            Ok(!self.to_boolean(d))
        })();
        if !matches!(result, Ok(true)) {
            self.set_done(r);
        }
        result
    }

    /// IteratorStepValue (7.4.10): the next value, or `None` when done. Any error marks the
    /// record done (so it is not closed after).
    pub(crate) fn iterator_step_value(&mut self, r: ObjRef) -> JsResult<Option<Value>> {
        let (iterator, next, done) = self.record(r);
        if done {
            return Ok(None);
        }
        let result = (|| {
            let res = self.call(next, iterator, &[])?;
            let Value::Object(res) = res else {
                return Err(self.type_error("Iterator result is not an object"));
            };
            let kd = self.heap.key("done");
            let d = self.get_prop(res, kd)?;
            if self.to_boolean(d) {
                return Ok(None);
            }
            let kv = self.heap.key("value");
            Ok(Some(self.get_prop(res, kv)?))
        })();
        match &result {
            Ok(Some(_)) => {}
            _ => self.set_done(r),
        }
        result
    }

    /// IteratorClose (7.4.11). `normal`: the completion being carried is not a throw, so the
    /// return method's errors and a non-object result are thrown; otherwise they are dropped.
    pub(crate) fn iterator_close(&mut self, r: ObjRef, normal: bool) -> JsResult<()> {
        let (iterator, _, done) = self.record(r);
        if done {
            return Ok(());
        }
        self.set_done(r);
        let Value::Object(it) = iterator else { return Ok(()) };
        let kr = self.heap.key("return");
        let inner = (|| {
            let Some(ret) = self.get_method(it, kr, iterator)? else { return Ok(None) };
            Ok(Some(self.call(ret, iterator, &[])?))
        })();
        if !normal {
            return Ok(());
        }
        match inner? {
            Some(Value::Object(_)) | None => Ok(()),
            Some(_) => Err(self.type_error("Iterator result is not an object")),
        }
    }

    /// The rest of an iterator as an array (for `...rest` in patterns).
    pub(crate) fn iterator_to_array(&mut self, r: ObjRef) -> JsResult<ObjRef> {
        let mut items = Vec::new();
        while let Some(v) = self.iterator_step_value(r)? {
            items.push(v);
            if items.len() > (1 << 26) {
                return Err(self.range_error("Invalid array length"));
            }
        }
        Ok(self.create_array_from_list(&items))
    }

    /// Closes the open records among the operand stack values above `len`, top first.
    /// `normal`: the first error is returned (and the records under it are closed as for a
    /// throw); otherwise errors are dropped.
    pub(crate) fn close_records_above(&mut self, len: usize, normal: bool) -> JsResult<()> {
        let mut first: Option<Value> = None;
        let mut i = self.vm.stack.len();
        while i > len {
            i -= 1;
            let Some(v) = self.vm.stack.get(i).copied() else { continue };
            if let Some(r) = self.is_open_record(v) {
                if let Err(e) = self.iterator_close(r, normal && first.is_none()) {
                    first.get_or_insert(e);
                }
            }
        }
        match first {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// CreateIterResultObject (7.4.14).
    pub fn iter_result(&mut self, value: Value, done: bool) -> Value {
        let o = self.new_plain_object();
        let (kv, kd) = (self.heap.key("value"), self.heap.key("done"));
        let attrs = crate::runtime::shape::Attrs::DEFAULT;
        use crate::runtime::object::PropValue;
        self.heap.own_put(o, kv, attrs, PropValue::Data(value));
        self.heap.own_put(o, kd, attrs, PropValue::Data(Value::Bool(done)));
        Value::Object(o)
    }

    /// CreateArrayIterator (23.1.5.1) / CreateStringIterator (22.1.5.1, kind 3).
    pub fn new_array_iterator(&mut self, target: Value, kind: u8) -> ObjRef {
        let proto = if kind == 3 {
            self.intrinsics.string_iterator_prototype
        } else {
            self.intrinsics.array_iterator_prototype
        };
        self.new_object_of(Some(proto), ObjectKind::ArrayIterator(ArrayIter { target: Some(target), index: 0, kind }))
    }

    /// %ArrayIteratorPrototype%.next and %StringIteratorPrototype%.next (23.1.5.2.1, 22.1.5.2.1).
    pub fn array_iterator_next(&mut self, this: Value, string: bool) -> JsResult<Value> {
        let state = match this {
            Value::Object(o) => match &self.heap.obj(o).kind {
                ObjectKind::ArrayIterator(a) if (a.kind == 3) == string => Some((o, a.target, a.index, a.kind)),
                _ => None,
            },
            _ => None,
        };
        let Some((o, target, index, kind)) = state else {
            return Err(self.type_error("next called on an incompatible receiver"));
        };
        let Some(target) = target else { return Ok(self.iter_result(Value::Undefined, true)) };
        let finish = |agent: &mut Agent| {
            if let ObjectKind::ArrayIterator(a) = &mut agent.heap.obj_mut(o).kind {
                a.target = None;
            }
            agent.iter_result(Value::Undefined, true)
        };
        let advance = |agent: &mut Agent, by: u32| {
            if let ObjectKind::ArrayIterator(a) = &mut agent.heap.obj_mut(o).kind {
                a.index += by;
            }
        };
        if kind == 3 {
            let Value::String(s) = target else { unreachable!() };
            let units = self.heap.units_of(s);
            let len = units.len();
            if index as usize >= len {
                return Ok(finish(self));
            }
            let first = units.at(index as usize);
            let mut n = 1;
            if (0xD800..0xDC00).contains(&first) && (index as usize + 1) < len {
                let second = units.at(index as usize + 1);
                if (0xDC00..0xE000).contains(&second) {
                    n = 2;
                }
            }
            let piece: Vec<u16> = (0..n).map(|k| units.at(index as usize + k)).collect();
            let v = Value::String(self.heap.alloc_units(&piece));
            advance(self, n as u32);
            return Ok(self.iter_result(v, false));
        }
        let Value::Object(t) = target else { unreachable!() };
        // 23.1.5.2.1: a typed array's length now, a TypeError once it is detached or out of bounds.
        let len = if crate::builtins::typed::is_typed_array(self, t) {
            match crate::builtins::typed::length(self, t) {
                Some(l) => l as f64,
                None => return Err(self.type_error("the typed array is detached or out of bounds")),
            }
        } else {
            self.length_of_array_like(t)?
        };
        if index as f64 >= len {
            return Ok(finish(self));
        }
        // The next index is the one read before the length, plus one: a getter of "length" that
        // calls next itself does not move this call (23.1.5.1).
        if let ObjectKind::ArrayIterator(a) = &mut self.heap.obj_mut(o).kind {
            a.index = index + 1;
        }
        let i = Value::Number(index as f64);
        let v = match kind {
            1 => i,
            _ => {
                let e = self.get_prop(t, PropertyKey::Index(index))?;
                if kind == 0 {
                    e
                } else {
                    Value::Object(self.create_array_from_list(&[i, e]))
                }
            }
        };
        Ok(self.iter_result(v, false))
    }
}
