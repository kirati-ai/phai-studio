//! String values (6.1.4): sequences of 16-bit code units, lone surrogates allowed.
//!
//! A string is stored as Latin-1 bytes when every unit is below 256 (half the memory), else as
//! UTF-16 units. Concatenation of longer strings makes a rope (the two halves), flattened the first
//! time its units are read, so `s += x` in a loop costs linear time, not quadratic. Flattening walks
//! the rope with an explicit stack: a rope a million deep is flattened without recursion.
//!
//! Strings used as property keys are interned ([`Heap::intern`]): one cell per distinct content,
//! so keys compare by handle. The table of interned strings is weak (gc.rs).

use std::hash::{Hash, Hasher};

use super::gc::{Cell, Handle, Heap, StrRef};

/// The longest string: 2^30 - 2 code units, as engines in browsers allow (6.1.4 allows 2^53 - 1;
/// the rest is the implementation's limit). A longer result is a RangeError.
pub const MAX_STRING_LENGTH: usize = (1 << 30) - 2;

/// Results up to this many units are copied flat rather than made a rope.
const FLAT_CONCAT: usize = 24;

pub enum JsString {
    Latin1(Box<[u8]>),
    Utf16(Box<[u16]>),
    Rope { left: StrRef, right: StrRef, len: u32 },
}

impl JsString {
    pub(crate) fn len(&self) -> usize {
        match self {
            JsString::Latin1(b) => b.len(),
            JsString::Utf16(u) => u.len(),
            JsString::Rope { len, .. } => *len as usize,
        }
    }

    pub(crate) fn owned_bytes(&self) -> usize {
        match self {
            JsString::Latin1(b) => b.len(),
            JsString::Utf16(u) => u.len() * 2,
            JsString::Rope { .. } => 0,
        }
    }

    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        if let JsString::Rope { left, right, .. } = self {
            out.push(left.0);
            out.push(right.0);
        }
    }

    fn from_units(units: &[u16]) -> JsString {
        if units.iter().all(|&u| u < 256) {
            JsString::Latin1(units.iter().map(|&u| u as u8).collect())
        } else {
            JsString::Utf16(units.into())
        }
    }
}

/// A flat string's units, borrowed.
#[derive(Clone, Copy)]
pub enum Units<'a> {
    Latin1(&'a [u8]),
    Utf16(&'a [u16]),
}

impl<'a> Units<'a> {
    pub fn len(&self) -> usize {
        match self {
            Units::Latin1(b) => b.len(),
            Units::Utf16(u) => u.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn at(&self, i: usize) -> u16 {
        match self {
            Units::Latin1(b) => b[i] as u16,
            Units::Utf16(u) => u[i],
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = u16> + 'a {
        let (l, u): (&'a [u8], &'a [u16]) = match *self {
            Units::Latin1(b) => (b, &[]),
            Units::Utf16(u) => (&[], u),
        };
        l.iter().map(|&b| b as u16).chain(u.iter().copied())
    }

    pub fn to_vec(&self) -> Vec<u16> {
        self.iter().collect()
    }

    /// As Rust text; a lone surrogate becomes U+FFFD.
    pub fn to_string_lossy(&self) -> String {
        match self {
            Units::Latin1(b) => b.iter().map(|&c| c as char).collect(),
            Units::Utf16(u) => String::from_utf16_lossy(u),
        }
    }

    pub fn eq_units(&self, other: &Units) -> bool {
        match (self, other) {
            (Units::Latin1(a), Units::Latin1(b)) => a == b,
            (Units::Utf16(a), Units::Utf16(b)) => a == b,
            _ => self.len() == other.len() && self.iter().eq(other.iter()),
        }
    }

    /// The order of 7.2.13 IsLessThan for strings: code unit by code unit.
    pub fn cmp_units(&self, other: &Units) -> std::cmp::Ordering {
        self.iter().cmp(other.iter())
    }

    /// A hash of the code units, the same whichever way they are stored.
    pub fn hash_units(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.len().hash(&mut h);
        for u in self.iter() {
            h.write_u16(u);
        }
        h.finish()
    }

    /// Whether this is an array index (6.1.7: a canonical numeric string of an integer below
    /// 2^32 - 1), and which.
    pub fn array_index(&self) -> Option<u32> {
        let n = self.len();
        if n == 0 || n > 10 {
            return None;
        }
        if n > 1 && self.at(0) == b'0' as u16 {
            return None;
        }
        let mut v: u64 = 0;
        for u in self.iter() {
            if !(b'0' as u16..=b'9' as u16).contains(&u) {
                return None;
            }
            v = v * 10 + (u - b'0' as u16) as u64;
        }
        (v < u32::MAX as u64).then_some(v as u32)
    }
}

/// A string past [`MAX_STRING_LENGTH`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StringTooLong;

impl Heap {
    pub fn alloc_str(&mut self, s: &str) -> StrRef {
        let s = if s.chars().all(|c| (c as u32) < 256) {
            JsString::Latin1(s.chars().map(|c| c as u8).collect())
        } else {
            JsString::Utf16(s.encode_utf16().collect())
        };
        StrRef(self.alloc(Cell::String(s)))
    }

    pub fn alloc_units(&mut self, units: &[u16]) -> StrRef {
        StrRef(self.alloc(Cell::String(JsString::from_units(units))))
    }

    fn string(&self, s: StrRef) -> &JsString {
        match self.cell(s.0) {
            Cell::String(j) => j,
            _ => panic!("not a string"),
        }
    }

    pub fn str_len(&self, s: StrRef) -> usize {
        self.string(s).len()
    }

    /// `a` followed by `b` (the + of 13.15.3 ApplyStringOrNumericBinaryOperator).
    pub fn concat(&mut self, a: StrRef, b: StrRef) -> Result<StrRef, StringTooLong> {
        let (la, lb) = (self.str_len(a), self.str_len(b));
        if la + lb > MAX_STRING_LENGTH {
            return Err(StringTooLong);
        }
        if lb == 0 {
            return Ok(a);
        }
        if la == 0 {
            return Ok(b);
        }
        if la + lb <= FLAT_CONCAT {
            let mut v = self.units(a).to_vec();
            v.extend(self.units(b).iter());
            return Ok(self.alloc_units(&v));
        }
        Ok(StrRef(self.alloc(Cell::String(JsString::Rope { left: a, right: b, len: (la + lb) as u32 }))))
    }

    /// Makes `s` flat (a rope's halves copied into one), so its units can be borrowed.
    pub fn flatten(&mut self, s: StrRef) {
        let JsString::Rope { len, .. } = self.string(s) else { return };
        let len = *len as usize;
        let mut wide = false;
        let mut leaves: Vec<StrRef> = Vec::new();
        let mut stack = vec![s];
        // In order: left before right.
        while let Some(r) = stack.pop() {
            match self.string(r) {
                JsString::Rope { left, right, .. } => {
                    stack.push(*right);
                    stack.push(*left);
                }
                JsString::Utf16(u) => {
                    wide |= u.iter().any(|&x| x >= 256);
                    leaves.push(r);
                }
                JsString::Latin1(_) => leaves.push(r),
            }
        }
        let flat = if wide {
            let mut v: Vec<u16> = Vec::with_capacity(len);
            for l in &leaves {
                match self.string(*l) {
                    JsString::Latin1(b) => v.extend(b.iter().map(|&c| c as u16)),
                    JsString::Utf16(u) => v.extend_from_slice(u),
                    JsString::Rope { .. } => unreachable!(),
                }
            }
            JsString::Utf16(v.into())
        } else {
            let mut v: Vec<u8> = Vec::with_capacity(len);
            for l in &leaves {
                match self.string(*l) {
                    JsString::Latin1(b) => v.extend_from_slice(b),
                    JsString::Utf16(u) => v.extend(u.iter().map(|&c| c as u8)),
                    JsString::Rope { .. } => unreachable!(),
                }
            }
            JsString::Latin1(v.into())
        };
        *self.cell_mut(s.0) = Cell::String(flat);
    }

    /// The units of a flat string. Panics on a rope: call [`Heap::flatten`] first, or use
    /// [`Heap::units_of`].
    pub fn units(&self, s: StrRef) -> Units<'_> {
        match self.string(s) {
            JsString::Latin1(b) => Units::Latin1(b),
            JsString::Utf16(u) => Units::Utf16(u),
            JsString::Rope { .. } => panic!("units of a rope: flatten it first"),
        }
    }

    /// The units of `s`, flattening it first if it is a rope.
    pub fn units_of(&mut self, s: StrRef) -> Units<'_> {
        self.flatten(s);
        self.units(s)
    }

    pub fn to_rust_string(&mut self, s: StrRef) -> String {
        self.units_of(s).to_string_lossy()
    }

    /// Whether two strings hold the same code units.
    pub fn str_eq(&mut self, a: StrRef, b: StrRef) -> bool {
        if a == b {
            return true;
        }
        if self.str_len(a) != self.str_len(b) {
            return false;
        }
        self.flatten(a);
        self.flatten(b);
        self.units(a).eq_units(&self.units(b))
    }

    /// The one interned string with `s`'s content (`s` itself if none was interned yet).
    pub fn intern(&mut self, s: StrRef) -> StrRef {
        self.flatten(s);
        let h = self.units(s).hash_units();
        if let Some(list) = self.atoms.get(&h) {
            let u = self.units(s);
            for &a in list {
                if a == s || self.units(a).eq_units(&u) {
                    return a;
                }
            }
        }
        self.atoms.entry(h).or_default().push(s);
        s
    }

    /// The interned string for `text`, made if needed.
    pub fn intern_str(&mut self, text: &str) -> StrRef {
        let units: Vec<u16> = text.encode_utf16().collect();
        self.intern_units(&units)
    }

    pub fn intern_units(&mut self, units: &[u16]) -> StrRef {
        let probe = if units.iter().all(|&u| u < 256) {
            let b: Vec<u8> = units.iter().map(|&u| u as u8).collect();
            let h = Units::Latin1(&b).hash_units();
            (h, b.len())
        } else {
            (Units::Utf16(units).hash_units(), units.len())
        };
        if let Some(list) = self.atoms.get(&probe.0) {
            for &a in list {
                if self.units(a).eq_units(&Units::Utf16(units)) {
                    return a;
                }
            }
        }
        let s = self.alloc_units(units);
        self.atoms.entry(probe.0).or_default().push(s);
        s
    }

    /// Whether `s` is the interned copy of its content.
    pub fn is_interned(&self, s: StrRef) -> bool {
        let JsString::Rope { .. } = self.string(s) else {
            let h = self.units(s).hash_units();
            return self.atoms.get(&h).is_some_and(|l| l.contains(&s));
        };
        false
    }
}
