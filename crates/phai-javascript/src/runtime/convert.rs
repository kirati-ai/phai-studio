//! Type conversion (7.1) and testing and comparison (7.2) of language values.

use std::cmp::Ordering;

use super::agent::{Agent, JsResult};
use super::gc::{ObjRef, StrRef};
use super::number;
use super::value::{PropertyKey, Value};
use crate::bigint::BigInt;

/// The hint of ToPrimitive (7.1.1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hint {
    Default,
    String,
    Number,
}

/// A Number or a BigInt: what ToNumeric gives.
#[derive(Clone, Debug)]
pub enum Numeric {
    Number(f64),
    BigInt(BigInt),
}

impl Agent {
    /// ToPrimitive (7.1.1).
    pub fn to_primitive(&mut self, v: Value, hint: Hint) -> JsResult<Value> {
        let Value::Object(o) = v else { return Ok(v) };
        let key = super::value::PropertyKey::Symbol(self.symbols.to_primitive);
        if let Some(exotic) = self.get_method(o, key, v)? {
            let h = match hint {
                Hint::Default => "default",
                Hint::String => "string",
                Hint::Number => "number",
            };
            let h = Value::String(self.heap.intern_str(h));
            let r = self.call(exotic, v, &[h])?;
            if matches!(r, Value::Object(_)) {
                return Err(self.type_error("Cannot convert object to primitive value"));
            }
            return Ok(r);
        }
        self.ordinary_to_primitive(o, if hint == Hint::String { Hint::String } else { Hint::Number })
    }

    /// OrdinaryToPrimitive (7.1.1.1).
    pub fn ordinary_to_primitive(&mut self, o: ObjRef, hint: Hint) -> JsResult<Value> {
        let names = if hint == Hint::String {
            [self.names.to_string, self.names.value_of]
        } else {
            [self.names.value_of, self.names.to_string]
        };
        for name in names {
            let m = self.get_prop(o, name)?;
            if self.is_callable(m) {
                let r = self.call(m, Value::Object(o), &[])?;
                if !matches!(r, Value::Object(_)) {
                    return Ok(r);
                }
            }
        }
        Err(self.type_error("Cannot convert object to primitive value"))
    }

    /// ToBoolean (7.1.2).
    pub fn to_boolean(&self, v: Value) -> bool {
        match v {
            Value::Undefined | Value::Null => false,
            Value::Bool(b) => b,
            Value::Number(n) => !(n == 0.0 || n.is_nan()),
            Value::String(s) => self.heap.str_len(s) != 0,
            Value::Symbol(_) => true,
            // B.3.6.1: an object with [[IsHTMLDDA]] is false.
            Value::Object(o) => !self.heap.obj(o).html_dda,
            Value::BigInt(b) => !self.heap.bigint(b).is_zero(),
        }
    }

    /// Gives `o` an [[IsHTMLDDA]] internal slot (B.3.6): a host's `document.all`, Test262's
    /// `$262.IsHTMLDDA`.
    pub fn make_html_dda(&mut self, o: ObjRef) {
        self.heap.obj_mut(o).html_dda = true;
    }

    /// ToNumeric (7.1.3).
    pub fn to_numeric(&mut self, v: Value) -> JsResult<Numeric> {
        let p = self.to_primitive(v, Hint::Number)?;
        if let Value::BigInt(b) = p {
            return Ok(Numeric::BigInt(self.heap.bigint(b).clone()));
        }
        Ok(Numeric::Number(self.to_number(p)?))
    }

    /// ToNumber (7.1.4).
    pub fn to_number(&mut self, v: Value) -> JsResult<f64> {
        match v {
            Value::Undefined => Ok(f64::NAN),
            Value::Null => Ok(0.0),
            Value::Bool(b) => Ok(b as u8 as f64),
            Value::Number(n) => Ok(n),
            Value::String(s) => Ok(self.string_to_number(s)),
            Value::Symbol(_) => Err(self.type_error("Cannot convert a Symbol value to a number")),
            Value::BigInt(_) => Err(self.type_error("Cannot convert a BigInt value to a number")),
            Value::Object(_) => {
                let p = self.to_primitive(v, Hint::Number)?;
                self.to_number(p)
            }
        }
    }

    /// StringToNumber (7.1.4.1.1).
    pub fn string_to_number(&mut self, s: StrRef) -> f64 {
        number::string_to_number(self.heap.units_of(s).iter())
    }

    /// ToIntegerOrInfinity (7.1.5).
    pub fn to_integer_or_infinity(&mut self, v: Value) -> JsResult<f64> {
        Ok(number::to_integer_or_infinity(self.to_number(v)?))
    }

    /// ToInt32 (7.1.6).
    pub fn to_int32(&mut self, v: Value) -> JsResult<i32> {
        Ok(number::to_int32(self.to_number(v)?))
    }

    /// ToUint32 (7.1.7).
    pub fn to_uint32(&mut self, v: Value) -> JsResult<u32> {
        Ok(number::to_uint32(self.to_number(v)?))
    }

    /// ToBigInt (7.1.13).
    pub fn to_bigint(&mut self, v: Value) -> JsResult<BigInt> {
        let p = self.to_primitive(v, Hint::Number)?;
        match p {
            Value::Undefined | Value::Null => Err(self.type_error("Cannot convert to a BigInt")),
            Value::Bool(b) => Ok(BigInt::from_i64(b as i64)),
            Value::BigInt(b) => Ok(self.heap.bigint(b).clone()),
            Value::Number(_) => Err(self.type_error("Cannot convert a Number to a BigInt")),
            Value::String(s) => {
                let units = self.heap.units_of(s);
                let text: String = char::decode_utf16(units.iter()).map(|r| r.unwrap_or('\u{FFFD}')).collect();
                match BigInt::from_js_string_checked(&text) {
                    Ok(Some(b)) => Ok(b),
                    Ok(None) => {
                        let e = self.intrinsics.syntax_error_prototype;
                        Err(self.new_error(e, "Cannot convert the string to a BigInt"))
                    }
                    Err(_) => Err(self.range_error("Maximum BigInt size exceeded")),
                }
            }
            Value::Symbol(_) => Err(self.type_error("Cannot convert a Symbol value to a BigInt")),
            Value::Object(_) => unreachable!("ToPrimitive gave an object"),
        }
    }

    /// StringToBigInt (7.1.14).
    pub fn string_to_bigint(&mut self, s: StrRef) -> Option<BigInt> {
        let units = self.heap.units_of(s);
        // A lone surrogate is no digit: anything that stands for it makes the string invalid.
        let text: String = char::decode_utf16(units.iter()).map(|r| r.unwrap_or('\u{FFFD}')).collect();
        BigInt::from_js_string(&text)
    }

    /// ToString (7.1.17).
    pub fn to_string(&mut self, v: Value) -> JsResult<StrRef> {
        Ok(match v {
            Value::Undefined => self.heap.intern_str("undefined"),
            Value::Null => self.heap.intern_str("null"),
            Value::Bool(true) => self.heap.intern_str("true"),
            Value::Bool(false) => self.heap.intern_str("false"),
            Value::Number(n) => {
                let t = number::to_string(n);
                self.heap.alloc_str(&t)
            }
            Value::String(s) => s,
            Value::Symbol(_) => return Err(self.type_error("Cannot convert a Symbol value to a string")),
            Value::BigInt(b) => {
                let t = self.heap.bigint(b).to_string_radix(10);
                self.heap.alloc_str(&t)
            }
            Value::Object(_) => {
                let p = self.to_primitive(v, Hint::String)?;
                return self.to_string(p);
            }
        })
    }

    /// ToPropertyKey (7.1.19).
    pub fn to_property_key(&mut self, v: Value) -> JsResult<PropertyKey> {
        // Numbers that are array indices need no string.
        if let Value::Number(n) = v {
            if n >= 0.0 && n < u32::MAX as f64 && n.fract() == 0.0 && !(n == 0.0 && n.is_sign_negative()) {
                return Ok(PropertyKey::Index(n as u32));
            }
        }
        let k = self.to_primitive(v, Hint::String)?;
        if let Value::Symbol(s) = k {
            return Ok(PropertyKey::Symbol(s));
        }
        let s = self.to_string(k)?;
        Ok(self.heap.key_from_string(s))
    }

    /// ToObject (7.1.18) for objects; primitives' wrapper objects come with their built-ins (จ3).
    /// The wrapper object ToObject makes (7.1.18), or a constructor with `proto`: a String
    /// object (StringCreate, 10.4.3.4) gets its "length".
    pub fn wrap_primitive(&mut self, v: Value, proto: Option<ObjRef>) -> ObjRef {
        let i = &self.intrinsics;
        let default = match v {
            Value::Bool(_) => i.boolean_prototype,
            Value::Number(_) => i.number_prototype,
            Value::String(_) => i.string_prototype,
            Value::Symbol(_) => i.symbol_prototype,
            _ => i.bigint_prototype,
        };
        let o = self.new_object_of(Some(proto.unwrap_or(default)), crate::runtime::object::ObjectKind::Primitive(v));
        if let Value::String(s) = v {
            let n = self.heap.str_len(s) as f64;
            let kl = self.names.length;
            self.heap.own_put(o, kl, crate::runtime::shape::Attrs::data(false, false, false), crate::runtime::object::PropValue::Data(Value::Number(n)));
        }
        o
    }

    pub fn to_object(&mut self, v: Value) -> JsResult<ObjRef> {
        match v {
            Value::Object(o) => Ok(o),
            Value::Undefined | Value::Null => Err(self.type_error("Cannot convert undefined or null to object")),
            _ => Ok(self.wrap_primitive(v, None)),
        }
    }

    // ---- 7.2 testing and comparison ----

    /// SameValue (7.2.10).
    pub fn same_value(&mut self, x: Value, y: Value) -> bool {
        match (x, y) {
            (Value::Number(a), Value::Number(b)) => number::same_value(a, b),
            _ => self.same_value_non_number(x, y),
        }
    }

    /// SameValueZero (7.2.11).
    pub fn same_value_zero(&mut self, x: Value, y: Value) -> bool {
        match (x, y) {
            (Value::Number(a), Value::Number(b)) => number::same_value_zero(a, b),
            _ => self.same_value_non_number(x, y),
        }
    }

    /// SameValueNonNumber (7.2.12).
    fn same_value_non_number(&mut self, x: Value, y: Value) -> bool {
        match (x, y) {
            (Value::Undefined, Value::Undefined) | (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::String(a), Value::String(b)) => self.heap.str_eq(a, b),
            (Value::Symbol(a), Value::Symbol(b)) => a == b,
            (Value::BigInt(a), Value::BigInt(b)) => a == b || self.heap.bigint(a) == self.heap.bigint(b),
            (Value::Object(a), Value::Object(b)) => a == b,
            _ => false,
        }
    }

    /// IsStrictlyEqual (7.2.15).
    pub fn is_strictly_equal(&mut self, x: Value, y: Value) -> bool {
        match (x, y) {
            (Value::Number(a), Value::Number(b)) => a == b,
            _ => self.same_value_non_number(x, y),
        }
    }

    /// IsLooselyEqual (7.2.14).
    pub fn is_loosely_equal(&mut self, x: Value, y: Value) -> JsResult<bool> {
        let (mut x, mut y) = (x, y);
        // A loop instead of the spec's recursion: each turn makes one side more primitive.
        loop {
            if std::mem::discriminant(&x) == std::mem::discriminant(&y) {
                return Ok(self.is_strictly_equal(x, y));
            }
            match (x, y) {
                (Value::Undefined | Value::Null, Value::Undefined | Value::Null) => return Ok(true),
                // B.3.6.2: an object with [[IsHTMLDDA]] is loosely equal to undefined and null.
                (Value::Undefined | Value::Null, Value::Object(o)) | (Value::Object(o), Value::Undefined | Value::Null) => {
                    return Ok(self.heap.obj(o).html_dda);
                }
                (Value::Number(a), Value::String(s)) => return Ok(a == self.string_to_number(s)),
                (Value::String(s), Value::Number(b)) => return Ok(self.string_to_number(s) == b),
                (Value::BigInt(b), Value::String(s)) | (Value::String(s), Value::BigInt(b)) => {
                    return Ok(match self.string_to_bigint(s) {
                        Some(n) => &n == self.heap.bigint(b),
                        None => false,
                    });
                }
                (Value::Bool(b), _) => x = Value::Number(b as u8 as f64),
                (_, Value::Bool(b)) => y = Value::Number(b as u8 as f64),
                (Value::String(_) | Value::Number(_) | Value::BigInt(_) | Value::Symbol(_), Value::Object(_)) => {
                    y = self.to_primitive(y, Hint::Default)?;
                }
                (Value::Object(_), Value::String(_) | Value::Number(_) | Value::BigInt(_) | Value::Symbol(_)) => {
                    x = self.to_primitive(x, Hint::Default)?;
                }
                (Value::BigInt(b), Value::Number(n)) | (Value::Number(n), Value::BigInt(b)) => {
                    return Ok(self.heap.bigint(b).cmp_f64(n) == Some(Ordering::Equal));
                }
                _ => return Ok(false),
            }
        }
    }

    /// IsLessThan (7.2.13): Some(x < y), or None (undefined) when a NaN is involved. The two
    /// are already primitives, converted in the order LeftFirst asks (the caller's job).
    pub fn is_less_than_primitive(&mut self, px: Value, py: Value) -> JsResult<Option<bool>> {
        if let (Value::String(a), Value::String(b)) = (px, py) {
            self.heap.flatten(a);
            self.heap.flatten(b);
            return Ok(Some(self.heap.units(a).cmp_units(&self.heap.units(b)) == Ordering::Less));
        }
        if let (Value::BigInt(a), Value::String(s)) = (px, py) {
            let Some(ny) = self.string_to_bigint(s) else { return Ok(None) };
            return Ok(Some(self.heap.bigint(a) < &ny));
        }
        if let (Value::String(s), Value::BigInt(b)) = (px, py) {
            let Some(nx) = self.string_to_bigint(s) else { return Ok(None) };
            return Ok(Some(&nx < self.heap.bigint(b)));
        }
        let nx = self.to_numeric(px)?;
        let ny = self.to_numeric(py)?;
        Ok(match (nx, ny) {
            (Numeric::Number(a), Numeric::Number(b)) => number::less_than(a, b),
            (Numeric::BigInt(a), Numeric::BigInt(b)) => Some(a < b),
            (Numeric::BigInt(a), Numeric::Number(b)) => a.cmp_f64(b).map(|o| o == Ordering::Less),
            (Numeric::Number(a), Numeric::BigInt(b)) => b.cmp_f64(a).map(|o| o == Ordering::Greater),
        })
    }

    /// IsLessThan (7.2.13) on any values, converting them first in the order `left_first` says.
    pub fn is_less_than(&mut self, x: Value, y: Value, left_first: bool) -> JsResult<Option<bool>> {
        let (px, py) = if left_first {
            let px = self.to_primitive(x, Hint::Number)?;
            (px, self.to_primitive(y, Hint::Number)?)
        } else {
            let py = self.to_primitive(y, Hint::Number)?;
            (self.to_primitive(x, Hint::Number)?, py)
        };
        self.is_less_than_primitive(px, py)
    }

    /// `typeof` (13.5.3).
    pub fn type_of(&self, v: Value) -> &'static str {
        if let Value::Object(o) = v {
            // B.3.6.3: typeof of an object with [[IsHTMLDDA]] is "undefined".
            if self.heap.obj(o).html_dda {
                return "undefined";
            }
            if self.is_callable(v) {
                return "function";
            }
        }
        self.heap.type_of_primitive(&v)
    }
}
