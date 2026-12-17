//! จ1: the values the engine runs on - language values (6.1), objects with shapes (6.1.7, 10.1,
//! 10.4.2), the conversions of chapter 7 - and the heap and garbage collector that hold them.
//!
//! - [`gc`]: the heap, handles, mark and sweep at safe points, persistent roots.
//! - [`string`]: strings as Latin-1 or UTF-16, ropes for concatenation, interning.
//! - [`value`]: [`Value`] and [`PropertyKey`].
//! - [`number`]: the Number type's operations and integer conversions.
//! - [`shape`]: shapes shared by objects built alike; [`object`]: property storage.
//! - [`ops`]: the internal methods and the operations on objects of 7.3.
//! - [`convert`]: ToPrimitive, ToNumber, ToString... and the equalities of 7.2.
//! - [`agent`]: the agent and its realm: intrinsics, well-known symbols, built-in functions.

pub mod agent;
pub mod convert;
pub mod gc;
pub mod number;
pub mod object;
pub mod ops;
pub mod proxy;
pub mod shape;
pub mod string;
pub mod value;

pub use agent::{Agent, JsResult, NativeFn, OutOfMemory};
pub use gc::{BigRef, EnvRef, Handle, Heap, ObjRef, RootId, ShapeRef, StrRef, SymRef};
pub use ops::PropertyDescriptor;
pub use value::{PropertyKey, Value};
