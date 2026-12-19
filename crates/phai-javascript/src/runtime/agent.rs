//! The agent (9.7) and its one realm (9.3) so far: the heap, the well-known symbols (6.1.5.1),
//! the intrinsic objects the internal methods need, built-in functions, thrown errors, and the
//! collector's safe point.
//!
//! The intrinsics here are the bare objects (their prototypes, a few properties); their full
//! contents are จ3's built-ins.

use super::gc::{Handle, Heap, ObjRef, ShapeRef, StrRef, SymRef};
use super::object::{NativeFunction, ObjectKind, PropValue};
use super::shape::Attrs;
use super::value::{PropertyKey, Value};

/// The live heap is past its limit ([`Heap::limit_bytes`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OutOfMemory;

/// A completion that may throw: `Err` holds the thrown value (6.2.4 throw completion).
pub type JsResult<T> = Result<T, Value>;

/// A built-in function's steps: the agent, `this`, the arguments, and NewTarget (undefined for
/// a call, the constructor for `new`).
pub type NativeFn = fn(&mut Agent, Value, &[Value], Option<ObjRef>) -> JsResult<Value>;

/// The most calls of built-in functions inside one another (a getter calling a getter...): past
/// it, a RangeError, not a Rust stack overflow.
pub const MAX_NATIVE_DEPTH: u32 = 2000;

/// The well-known symbols (6.1.5.1, table 1).
pub struct WellKnownSymbols {
    pub async_dispose: SymRef,
    pub async_iterator: SymRef,
    pub dispose: SymRef,
    pub has_instance: SymRef,
    pub is_concat_spreadable: SymRef,
    pub iterator: SymRef,
    pub match_: SymRef,
    pub match_all: SymRef,
    pub replace: SymRef,
    pub search: SymRef,
    pub species: SymRef,
    pub split: SymRef,
    pub to_primitive: SymRef,
    pub to_string_tag: SymRef,
    pub unscopables: SymRef,
    /// Not well-known: ECMA-402's %Intl%.[[FallbackSymbol]] (4.3 Note 1, the legacy
    /// constructor calls of NumberFormat and DateTimeFormat), described
    /// "IntlLegacyConstructedSymbol".
    pub intl_fallback: SymRef,
}

/// The intrinsic objects needed so far (6.1.7.4, table 6).
pub struct Intrinsics {
    pub object_prototype: ObjRef,
    pub function_prototype: ObjRef,
    pub array_prototype: ObjRef,
    pub error_prototype: ObjRef,
    pub type_error_prototype: ObjRef,
    pub range_error_prototype: ObjRef,
    pub syntax_error_prototype: ObjRef,
    pub reference_error_prototype: ObjRef,
    /// The prototypes primitives look properties up on (their built-ins are จ3's).
    pub string_prototype: ObjRef,
    pub number_prototype: ObjRef,
    pub boolean_prototype: ObjRef,
    pub symbol_prototype: ObjRef,
    pub bigint_prototype: ObjRef,
    /// %ThrowTypeError% (10.2.4.1).
    pub throw_type_error: ObjRef,
    pub eval_error_prototype: ObjRef,
    pub uri_error_prototype: ObjRef,
    /// %Object% (the built-ins set it up: builtins::install).
    pub object_constructor: ObjRef,
    /// %IteratorPrototype%, %ArrayIteratorPrototype%, %StringIteratorPrototype%, and
    /// %Array.prototype.values% (set up by builtins::install).
    pub iterator_prototype: ObjRef,
    pub array_iterator_prototype: ObjRef,
    pub string_iterator_prototype: ObjRef,
    pub array_values: ObjRef,
    /// %eval%: a call of it by the name `eval` is a direct eval.
    pub eval: ObjRef,
    /// %GeneratorFunction.prototype% and %GeneratorPrototype% (27.3.3, 27.5.1).
    pub generator_function_prototype: ObjRef,
    pub generator_prototype: ObjRef,
    /// %Promise% and %Promise.prototype% (27.2).
    pub promise: ObjRef,
    pub promise_prototype: ObjRef,
    pub aggregate_error_prototype: ObjRef,
    /// %AsyncFunction.prototype% (27.7.3).
    pub async_function_prototype: ObjRef,
    /// %AsyncGeneratorFunction.prototype%, %AsyncGeneratorPrototype%, %AsyncIteratorPrototype%.
    pub async_generator_function_prototype: ObjRef,
    pub async_generator_prototype: ObjRef,
    pub async_iterator_prototype: ObjRef,
    pub async_from_sync_iterator_prototype: ObjRef,
    pub map_prototype: ObjRef,
    pub set_prototype: ObjRef,
    pub map_iterator_prototype: ObjRef,
    pub set_iterator_prototype: ObjRef,
    pub iterator_helper_prototype: ObjRef,
    pub array_buffer: ObjRef,
    pub array_buffer_prototype: ObjRef,
    pub shared_array_buffer: ObjRef,
    pub shared_array_buffer_prototype: ObjRef,
    pub data_view_prototype: ObjRef,
    pub weak_map_prototype: ObjRef,
    pub suppressed_error_prototype: ObjRef,
    pub suppressed_error: Option<ObjRef>,
    pub disposable_stack_prototype: ObjRef,
    pub async_disposable_stack_prototype: ObjRef,
    pub weak_set_prototype: ObjRef,
    pub weak_ref_prototype: ObjRef,
    pub finalization_registry_prototype: ObjRef,
    /// %TypedArray% and its prototype, then each kind's constructor and prototype (table 71's order).
    pub typed_array: ObjRef,
    pub typed_array_prototype: ObjRef,
    pub typed_ctors: [ObjRef; 12],
    pub typed_protos: [ObjRef; 12],
    pub wrap_for_valid_iterator_prototype: ObjRef,
    /// %Iterator% (its constructor checks it is not the new target itself).
    pub iterator_ctor: Option<ObjRef>,
    /// %Array% (ArraySpeciesCreate compares another realm's with it).
    pub array_constructor: Option<ObjRef>,
    pub date_prototype: ObjRef,
    pub regexp_prototype: ObjRef,
    pub regexp_constructor: Option<ObjRef>,
    pub regexp_string_iterator_prototype: ObjRef,
    /// %RegExp%'s legacy static values (Annex B RegExp legacy features), as properties of an
    /// object no script reaches.
    pub regexp_legacy: ObjRef,
    /// The Intl services' prototypes and constructors (builtins/intl: Collator, NumberFormat,
    /// DateTimeFormat, PluralRules, Locale, Segmenter, %SegmentsPrototype%,
    /// %SegmentIteratorPrototype%, ListFormat, RelativeTimeFormat, DisplayNames, DurationFormat).
    pub intl_protos: [ObjRef; 12],
    pub intl_ctors: [Option<ObjRef>; 12],
    /// %Intl%.[[FallbackSymbol]]: a symbol of each realm's own (ECMA-402 8.1).
    pub intl_fallback: Option<SymRef>,
    /// Temporal's prototypes: Duration, Instant, PlainDate, PlainDateTime, PlainMonthDay,
    /// PlainTime, PlainYearMonth, ZonedDateTime.
    pub temporal_protos: [ObjRef; 8],
}

impl Intrinsics {
    /// Every intrinsic in a fixed order (a missing one stands as %Object.prototype%), so two
    /// realms' lists match place by place.
    pub(crate) fn list(&self) -> Vec<ObjRef> {
        let i = self;
        let mut v = vec![
            i.object_prototype,
            i.function_prototype,
            i.array_prototype,
            i.error_prototype,
            i.type_error_prototype,
            i.range_error_prototype,
            i.syntax_error_prototype,
            i.reference_error_prototype,
            i.string_prototype,
            i.number_prototype,
            i.boolean_prototype,
            i.symbol_prototype,
            i.bigint_prototype,
            i.throw_type_error,
            i.eval_error_prototype,
            i.uri_error_prototype,
            i.object_constructor,
            i.iterator_prototype,
            i.array_iterator_prototype,
            i.string_iterator_prototype,
            i.array_values,
            i.eval,
            i.generator_function_prototype,
            i.generator_prototype,
            i.promise,
            i.promise_prototype,
            i.aggregate_error_prototype,
            i.async_function_prototype,
            i.async_generator_function_prototype,
            i.async_generator_prototype,
            i.async_iterator_prototype,
            i.async_from_sync_iterator_prototype,
            i.map_prototype,
            i.set_prototype,
            i.map_iterator_prototype,
            i.set_iterator_prototype,
            i.iterator_helper_prototype,
            i.array_buffer,
            i.array_buffer_prototype,
            i.shared_array_buffer,
            i.shared_array_buffer_prototype,
            i.data_view_prototype,
            i.weak_map_prototype,
            i.suppressed_error_prototype,
            i.disposable_stack_prototype,
            i.async_disposable_stack_prototype,
            i.weak_set_prototype,
            i.weak_ref_prototype,
            i.finalization_registry_prototype,
            i.typed_array,
            i.typed_array_prototype,
            i.wrap_for_valid_iterator_prototype,
        ];
        v.extend(i.typed_ctors);
        v.extend(i.typed_protos);
        v.push(i.date_prototype);
        v.push(i.regexp_prototype);
        v.push(i.regexp_string_iterator_prototype);
        v.push(i.regexp_legacy);
        v.extend(i.intl_protos);
        v.extend(i.temporal_protos);
        for o in [i.suppressed_error, i.iterator_ctor, i.array_constructor, i.regexp_constructor] {
            v.push(o.unwrap_or(i.object_prototype));
        }
        v
    }
}

/// Interned property names used by the engine itself.
pub struct Names {
    pub length: PropertyKey,
    pub name: PropertyKey,
    pub message: PropertyKey,
    pub prototype: PropertyKey,
    pub constructor: PropertyKey,
    pub to_string: PropertyKey,
    pub value_of: PropertyKey,
    pub caller: PropertyKey,
    pub arguments: PropertyKey,
    pub empty: StrRef,
}

pub struct Agent {
    pub heap: Heap,
    pub symbols: WellKnownSymbols,
    pub intrinsics: Intrinsics,
    pub names: Names,
    /// The shape every new object starts from.
    pub(crate) root_shape: ShapeRef,
    pub(crate) native_depth: u32,
    /// [[CanBlock]] (9.7): whether Atomics.wait may suspend this agent. False by default, as a
    /// page's main thread is; a worker or a shell sets it.
    pub can_block: bool,
    /// [[KeptAlive]] (9.10): what a WeakRef was made with or deref'd in this job, kept until it
    /// ends (ClearKeptObjects, in run_jobs).
    pub(crate) kept_objects: Vec<Value>,
    /// The module records, the module map and the host's loader (16.2, vm/module.rs).
    pub modules: crate::vm::module::Modules,
    /// Atomics.waitAsync's waiters not yet woken, in the order they came (WaiterList, 25.4.1).
    pub(crate) async_waiters: Vec<crate::builtins::atomics::AsyncWaiter>,
    /// The interpreter's frames, operand stack and realm (vm/interp.rs).
    pub vm: crate::vm::interp::VmState,
    /// The GlobalSymbolRegistry (20.4.2.2): Symbol.for's keys (interned) and back. What is
    /// registered lives as long as the agent, as the spec says it must (Symbol.for gives the
    /// same symbol for the same key for ever).
    pub(crate) symbol_registry: std::collections::HashMap<StrRef, SymRef>,
    pub(crate) symbol_keys: std::collections::HashMap<SymRef, StrRef>,
    /// Every realm: the running one's slot is empty (its record is `intrinsics` and
    /// `vm.realm`); see `switch_realm`.
    pub(crate) realms: Vec<Option<RealmRecord>>,
    pub(crate) realm_index: u16,
    /// The host's local time zone: the offset in milliseconds for a time value, `is_utc` when
    /// that value is UTC rather than local (21.4.1.25-26). UTC unless the host sets it.
    pub local_tz_offset: fn(f64, bool) -> f64,
    /// Compiled patterns by source and flags, the latest few (builtins/regexp.rs).
    pub(crate) regex_cache: Vec<(Vec<u16>, String, std::sync::Arc<crate::regex_engine::Regex>)>,
    /// Steps one regular expression match may take before it is a RangeError.
    pub regex_step_limit: u64,
    /// Each realm's last match positions for RegExp's legacy statics (builtins/regexp.rs);
    /// None once they are made unusable, no entry before the first match (all "").
    pub(crate) regexp_legacy_caps: std::collections::HashMap<u16, Option<Vec<i64>>>,
    /// The host's default locale (ECMA-402 6.2.4 DefaultLocale), a BCP 47 tag; Thai unless the
    /// host sets another (one this engine has no data for falls back to Thai).
    pub default_locale: String,
    /// What the host gave the agent (host.rs).
    pub host: crate::host::HostState,
}

impl Default for Agent {
    fn default() -> Self {
        Agent::new()
    }
}

fn noop(_: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Ok(Value::Undefined)
}

fn throw_type_error(agent: &mut Agent, _: Value, _: &[Value], _: Option<ObjRef>) -> JsResult<Value> {
    Err(agent.type_error("'caller', 'callee', and 'arguments' may not be accessed in strict mode"))
}

/// A realm's own objects before its built-ins (9.3.1 CreateRealm, CreateIntrinsics' first
/// objects, 9.3.3 SetRealmGlobalObject): made in `heap.current_realm`.
fn fresh_realm(heap: &mut Heap, root_shape: ShapeRef) -> (Intrinsics, crate::vm::interp::Realm) {
    let object_prototype = heap.alloc_object(None, root_shape, ObjectKind::Ordinary);
    // %Function.prototype% is itself a built-in function that returns undefined (20.2.3).
    let function_prototype = heap.alloc_object(
        Some(object_prototype),
        root_shape,
        ObjectKind::Native(NativeFunction { call: noop, constructor: false }),
    );
    let array_prototype = heap.alloc_object(
        Some(object_prototype),
        root_shape,
        ObjectKind::Array { length: 0, length_writable: true },
    );
    let error_prototype = heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary);
    let native_error = |heap: &mut Heap| heap.alloc_object(Some(error_prototype), root_shape, ObjectKind::Ordinary);
    let intrinsics = Intrinsics {
        object_prototype,
        function_prototype,
        array_prototype,
        error_prototype,
        type_error_prototype: native_error(heap),
        range_error_prototype: native_error(heap),
        syntax_error_prototype: native_error(heap),
        reference_error_prototype: native_error(heap),
        string_prototype: heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary),
        number_prototype: heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary),
        boolean_prototype: heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary),
        symbol_prototype: heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary),
        bigint_prototype: heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary),
        throw_type_error: heap.alloc_object(
            Some(function_prototype),
            root_shape,
            ObjectKind::Native(NativeFunction { call: throw_type_error, constructor: false }),
        ),
        eval_error_prototype: native_error(heap),
        uri_error_prototype: native_error(heap),
        object_constructor: object_prototype,
        iterator_prototype: object_prototype,
        array_iterator_prototype: object_prototype,
        string_iterator_prototype: object_prototype,
        array_values: object_prototype,
        eval: object_prototype,
        generator_function_prototype: object_prototype,
        generator_prototype: object_prototype,
        promise: object_prototype,
        promise_prototype: object_prototype,
        aggregate_error_prototype: object_prototype,
        async_function_prototype: object_prototype,
        async_generator_function_prototype: object_prototype,
        async_generator_prototype: object_prototype,
        async_iterator_prototype: object_prototype,
        async_from_sync_iterator_prototype: object_prototype,
        map_prototype: object_prototype,
        set_prototype: object_prototype,
        map_iterator_prototype: object_prototype,
        set_iterator_prototype: object_prototype,
        iterator_helper_prototype: object_prototype,
        array_buffer: object_prototype,
        array_buffer_prototype: object_prototype,
        shared_array_buffer: object_prototype,
        shared_array_buffer_prototype: object_prototype,
        data_view_prototype: object_prototype,
        weak_map_prototype: object_prototype,
        suppressed_error_prototype: object_prototype,
        suppressed_error: None,
        disposable_stack_prototype: object_prototype,
        async_disposable_stack_prototype: object_prototype,
        weak_set_prototype: object_prototype,
        weak_ref_prototype: object_prototype,
        finalization_registry_prototype: object_prototype,
        typed_array: object_prototype,
        typed_array_prototype: object_prototype,
        typed_ctors: [object_prototype; 12],
        typed_protos: [object_prototype; 12],
        wrap_for_valid_iterator_prototype: object_prototype,
        iterator_ctor: None,
        array_constructor: None,
        date_prototype: object_prototype,
        regexp_prototype: object_prototype,
        regexp_constructor: None,
        regexp_string_iterator_prototype: object_prototype,
        regexp_legacy: object_prototype,
        intl_protos: [object_prototype; 12],
        intl_ctors: [None; 12],
        intl_fallback: None,
        temporal_protos: [object_prototype; 8],
    };
    // The realm's global object and environment (9.3.3 SetRealmGlobalObject, 9.1.2.5).
    let global_object = heap.alloc_object(Some(object_prototype), root_shape, ObjectKind::Ordinary);
    let object_record = heap.alloc_env(None, crate::vm::env::EnvKind::Object { object: global_object, with: false });
    let global_env = heap.alloc_env(
        None,
        crate::vm::env::EnvKind::Global { object_record, global_this: global_object, var_names: Vec::new() },
    );
    (intrinsics, crate::vm::interp::Realm { global_object, global_env })
}

/// A realm put aside while another runs: its intrinsics and its global object and environment.
pub(crate) struct RealmRecord {
    pub(crate) intrinsics: Intrinsics,
    pub(crate) realm: crate::vm::interp::Realm,
}

/// How many realms an agent may make ($262.createRealm, later iframes): each holds all its
/// built-ins for as long as the agent lives, so the number is bounded.
pub const MAX_REALMS: usize = 1024;

impl Drop for Agent {
    /// Its Atomics.waitAsync waiters leave the waiter list every agent shares.
    fn drop(&mut self) {
        crate::builtins::atomics::forget_waiters(self);
        // Host values are told their objects are gone, as after a collection.
        for (o, host) in self.heap.take_hosts() {
            host.finalize(o);
        }
    }
}

impl Agent {
    pub fn new() -> Agent {
        let mut heap = Heap::new();
        let sym = |heap: &mut Heap, d: &str| {
            let s = heap.alloc_str(d);
            heap.alloc_symbol(Some(s))
        };
        let symbols = WellKnownSymbols {
            async_iterator: sym(&mut heap, "Symbol.asyncIterator"),
            has_instance: sym(&mut heap, "Symbol.hasInstance"),
            is_concat_spreadable: sym(&mut heap, "Symbol.isConcatSpreadable"),
            iterator: sym(&mut heap, "Symbol.iterator"),
            match_: sym(&mut heap, "Symbol.match"),
            match_all: sym(&mut heap, "Symbol.matchAll"),
            replace: sym(&mut heap, "Symbol.replace"),
            search: sym(&mut heap, "Symbol.search"),
            species: sym(&mut heap, "Symbol.species"),
            split: sym(&mut heap, "Symbol.split"),
            to_primitive: sym(&mut heap, "Symbol.toPrimitive"),
            to_string_tag: sym(&mut heap, "Symbol.toStringTag"),
            unscopables: sym(&mut heap, "Symbol.unscopables"),
            intl_fallback: sym(&mut heap, "IntlLegacyConstructedSymbol"),
            async_dispose: sym(&mut heap, "Symbol.asyncDispose"),
            dispose: sym(&mut heap, "Symbol.dispose"),
        };
        let names = Names {
            length: heap.key("length"),
            name: heap.key("name"),
            message: heap.key("message"),
            prototype: heap.key("prototype"),
            constructor: heap.key("constructor"),
            to_string: heap.key("toString"),
            value_of: heap.key("valueOf"),
            caller: heap.key("caller"),
            arguments: heap.key("arguments"),
            empty: heap.intern_str(""),
        };
        let root_shape = heap.alloc_root_shape();
        let (intrinsics, realm) = fresh_realm(&mut heap, root_shape);
        let vm = crate::vm::interp::VmState {
            stack: Vec::new(),
            frames: Vec::new(),
            realm,
            step_budget: None,
            interrupt: None,
            aborting: false,
            unsupported: None,
            jobs: Default::default(),
            stack_base: 0,
            max_stack_bytes: 512 * 1024,
        };
        let mut agent = Agent {
            heap,
            symbols,
            intrinsics,
            names,
            root_shape,
            native_depth: 0,
            can_block: false,
            kept_objects: Vec::new(),
            async_waiters: Vec::new(),
            modules: Default::default(),
            vm,
            symbol_registry: Default::default(),
            symbol_keys: Default::default(),
            realms: vec![None],
            realm_index: 0,
            local_tz_offset: crate::builtins::date::utc_offset,
            regex_cache: Vec::new(),
            regex_step_limit: crate::regex_engine::MAX_STEPS,
            regexp_legacy_caps: std::collections::HashMap::new(),
            default_locale: "th-TH".to_string(),
            host: Default::default(),
        };
        agent.finish_realm();
        agent
    }

    /// The rest of a realm, once the agent holds it as the running one: %ThrowTypeError%, the
    /// global object's value properties, the error prototypes' names, then every built-in.
    fn finish_realm(&mut self) {
        let agent = self;
        let global_object = agent.vm.realm.global_object;
        // %ThrowTypeError%: "length" 0, "name" "", both frozen; not extensible (10.2.4.1).
        let tte = agent.intrinsics.throw_type_error;
        let (kl, kn, empty) = (agent.names.length, agent.names.name, agent.names.empty);
        agent.heap.own_put(tte, kl, Attrs::data(false, false, false), PropValue::Data(Value::Number(0.0)));
        agent.heap.own_put(tte, kn, Attrs::data(false, false, false), PropValue::Data(Value::String(empty)));
        agent.heap.obj_mut(tte).extensible = false;
        // globalThis (19.1.1).
        let kg = agent.heap.key("globalThis");
        agent.heap.own_put(global_object, kg, Attrs::data(true, false, true), PropValue::Data(Value::Object(global_object)));
        // The value properties of the global object (19.1): frozen.
        for (n, v) in [("undefined", Value::Undefined), ("NaN", Value::Number(f64::NAN)), ("Infinity", Value::Number(f64::INFINITY))] {
            let k = agent.heap.key(n);
            agent.heap.own_put(global_object, k, Attrs::data(false, false, false), PropValue::Data(v));
        }
        // Each error prototype's "name" and "message" (20.5.3.2-3, 20.5.6.3.2-3).
        let protos = [
            (agent.intrinsics.error_prototype, "Error"),
            (agent.intrinsics.type_error_prototype, "TypeError"),
            (agent.intrinsics.range_error_prototype, "RangeError"),
            (agent.intrinsics.syntax_error_prototype, "SyntaxError"),
            (agent.intrinsics.reference_error_prototype, "ReferenceError"),
            (agent.intrinsics.eval_error_prototype, "EvalError"),
            (agent.intrinsics.uri_error_prototype, "URIError"),
        ];
        agent.intrinsics.object_constructor = agent.new_native_function(crate::builtins::object_ctor, "Object", 1, true);
        for (p, n) in protos {
            let name = Value::String(agent.heap.intern_str(n));
            let (kn, km, empty) = (agent.names.name, agent.names.message, agent.names.empty);
            agent.heap.own_put(p, kn, Attrs::data(true, false, true), PropValue::Data(name));
            agent.heap.own_put(p, km, Attrs::data(true, false, true), PropValue::Data(Value::String(empty)));
        }
        crate::builtins::install(agent);
    }

    /// The running realm's index.
    pub fn current_realm(&self) -> u16 {
        self.realm_index
    }

    /// Makes `to` the running realm (its intrinsics and global): the one running is put aside.
    pub fn switch_realm(&mut self, to: u16) {
        if to == self.realm_index {
            return;
        }
        let Some(rec) = self.realms.get_mut(to as usize).and_then(|r| r.take()) else { return };
        let old = RealmRecord {
            intrinsics: std::mem::replace(&mut self.intrinsics, rec.intrinsics),
            realm: std::mem::replace(&mut self.vm.realm, rec.realm),
        };
        self.realms[self.realm_index as usize] = Some(old);
        self.realm_index = to;
        self.heap.current_realm = to;
    }

    /// Runs `f`'s realm from now; the realm to go back to.
    pub(crate) fn enter_realm_of(&mut self, f: ObjRef) -> u16 {
        let back = self.realm_index;
        let r = self.heap.obj(f).realm;
        self.switch_realm(r);
        back
    }

    /// The realm an object was made in (a function's [[Realm]], 10.2.3 and 10.3.4).
    pub fn realm_of(&self, o: ObjRef) -> u16 {
        self.heap.obj(o).realm
    }

    /// CreateRealm + InitializeHostDefinedRealm's objects (9.3.1, 9.6): a new realm with its
    /// own built-ins and global object; the running realm stays as it was. A RangeError past
    /// [`MAX_REALMS`].
    pub fn create_realm(&mut self) -> JsResult<u16> {
        if self.realms.len() >= MAX_REALMS {
            return Err(self.range_error("too many realms"));
        }
        let idx = self.realms.len() as u16;
        let cur = self.realm_index;
        self.realms.push(None);
        self.heap.current_realm = idx;
        let (intrinsics, realm) = fresh_realm(&mut self.heap, self.root_shape);
        let old = RealmRecord {
            intrinsics: std::mem::replace(&mut self.intrinsics, intrinsics),
            realm: std::mem::replace(&mut self.vm.realm, realm),
        };
        self.realms[cur as usize] = Some(old);
        self.realm_index = idx;
        self.finish_realm();
        self.switch_realm(cur);
        Ok(idx)
    }

    /// The intrinsic of realm `r` that `x` is in the running realm (the same well-known one):
    /// GetPrototypeFromConstructor's default taken from the constructor's realm (10.1.14).
    pub(crate) fn intrinsic_in(&self, r: u16, x: ObjRef) -> ObjRef {
        if r == self.realm_index {
            return x;
        }
        let Some(Some(rec)) = self.realms.get(r as usize) else { return x };
        let here = self.intrinsics.list();
        match here.iter().position(|&o| o == x) {
            Some(i) => rec.intrinsics.list()[i],
            None => x,
        }
    }

    /// OrdinaryObjectCreate (10.1.12) with no additional internal slots.
    pub fn new_object(&mut self, proto: Option<ObjRef>) -> ObjRef {
        self.heap.alloc_object(proto, self.root_shape, ObjectKind::Ordinary)
    }

    /// An ordinary object whose [[Prototype]] is %Object.prototype%.
    pub fn new_plain_object(&mut self) -> ObjRef {
        self.new_object(Some(self.intrinsics.object_prototype))
    }

    /// An object of `kind` with prototype `proto`.
    pub fn new_object_of(&mut self, proto: Option<ObjRef>, kind: ObjectKind) -> ObjRef {
        self.heap.alloc_object(proto, self.root_shape, kind)
    }

    /// A string value from Rust text.
    pub fn string(&mut self, s: &str) -> Value {
        Value::String(self.heap.alloc_str(s))
    }

    /// The property key for Rust text.
    pub fn key(&mut self, s: &str) -> PropertyKey {
        self.heap.key(s)
    }

    /// CreateBuiltinFunction (10.3.4): a function object for `call`, with its "length" and
    /// "name" (10.2.9 SetFunctionName, 10.2.10 SetFunctionLength).
    pub fn new_native_function(&mut self, call: NativeFn, name: &str, length: u32, constructor: bool) -> ObjRef {
        let f = self.new_object_of(
            Some(self.intrinsics.function_prototype),
            ObjectKind::Native(NativeFunction { call, constructor }),
        );
        let attrs = Attrs::data(false, false, true);
        let (kl, kn) = (self.names.length, self.names.name);
        self.heap.own_put(f, kl, attrs, PropValue::Data(Value::Number(length as f64)));
        let name = Value::String(self.heap.intern_str(name));
        self.heap.own_put(f, kn, attrs, PropValue::Data(name));
        f
    }

    /// IsCallable (7.2.3).
    pub fn is_callable(&self, v: Value) -> bool {
        match v {
            Value::Object(o) => matches!(
                self.heap.obj(o).kind,
                ObjectKind::Native(_) | ObjectKind::Function(_) | ObjectKind::BoundFunction(_) | ObjectKind::Closure(_) | ObjectKind::HostFunction(_)
            ) || matches!(&self.heap.obj(o).kind, ObjectKind::Host(h) if h.callable)
                || matches!(&self.heap.obj(o).kind, ObjectKind::Proxy(p) if p.callable),
            _ => false,
        }
    }

    /// IsConstructor (7.2.4).
    pub fn is_constructor(&self, v: Value) -> bool {
        match v {
            Value::Object(o) => match &self.heap.obj(o).kind {
                ObjectKind::Native(NativeFunction { constructor, .. }) => *constructor,
                ObjectKind::Function(f) => f.constructible,
                ObjectKind::BoundFunction(b) => b.constructor,
                ObjectKind::Proxy(p) => p.constructor,
                ObjectKind::HostFunction(f) => f.constructor,
                ObjectKind::Host(h) => h.constructor,
                _ => false,
            },
            _ => false,
        }
    }

    /// The function a chain of bound functions ends at, with the this value, the arguments
    /// (each one's bound arguments first) and the new target its [[Construct]] would pass.
    fn unwrap_bound(&self, mut o: ObjRef, args: &[Value], mut nt: Option<ObjRef>) -> (ObjRef, Value, Vec<Value>, Option<ObjRef>) {
        let mut this = Value::Undefined;
        let mut all = args.to_vec();
        while let ObjectKind::BoundFunction(b) = &self.heap.obj(o).kind {
            this = b.this;
            if !b.args.is_empty() {
                let mut v = b.args.clone();
                v.extend_from_slice(&all);
                all = v;
            }
            if nt == Some(o) {
                nt = Some(b.target);
            }
            o = b.target;
        }
        (o, this, all, nt)
    }

    /// Call (7.3.14).
    pub fn call(&mut self, f: Value, this: Value, args: &[Value]) -> JsResult<Value> {
        if let Value::Object(o) = f {
            if let ObjectKind::BoundFunction(_) = self.heap.obj(o).kind {
                // 10.4.1.1, a chain of bound functions unwrapped in a loop.
                let (target, this, args, _) = self.unwrap_bound(o, args, None);
                return self.call(Value::Object(target), this, &args);
            }
        }
        if let Value::Object(o) = f {
            if let ObjectKind::Closure(c) = &self.heap.obj(o).kind {
                let call = c.call;
                self.check_native_stack()?;
                if self.native_depth >= MAX_NATIVE_DEPTH {
                    return Err(self.range_error("too much recursion"));
                }
                self.native_depth += 1;
                let back = self.enter_realm_of(o);
                let r = call(self, o, this, args);
                self.switch_realm(back);
                self.native_depth -= 1;
                return r;
            }
        }
        if let Value::Object(o) = f {
            if let ObjectKind::Proxy(p) = &self.heap.obj(o).kind {
                if !p.callable {
                    return Err(self.type_error("not a function"));
                }
                return self.proxy_call(o, this, args);
            }
        }
        if let Value::Object(o) = f {
            if let Some(r) = self.host_call(o, this, args, None) {
                return r;
            }
        }
        let native = match f {
            Value::Object(o) => match &self.heap.obj(o).kind {
                ObjectKind::Native(n) => Some(*n),
                ObjectKind::Function(_) => {
                    if self.native_depth >= MAX_NATIVE_DEPTH {
                        return Err(self.range_error("too much recursion"));
                    }
                    self.native_depth += 1;
                    let r = self.call_function(o, this, args);
                    self.native_depth -= 1;
                    return r;
                }
                _ => None,
            },
            _ => None,
        };
        let Some(n) = native else { return Err(self.type_error("not a function")) };
        self.check_native_stack()?;
        if self.native_depth >= MAX_NATIVE_DEPTH {
            return Err(self.range_error("too much recursion"));
        }
        self.native_depth += 1;
        // A built-in runs in its own realm (10.3.1 steps 4-6).
        let Value::Object(fo) = f else { unreachable!() };
        let back = self.enter_realm_of(fo);
        let r = (n.call)(self, this, args, None);
        self.switch_realm(back);
        self.native_depth -= 1;
        r
    }

    /// Construct (7.3.15) for built-in constructors: NewTarget defaults to `f`.
    pub fn construct(&mut self, f: Value, args: &[Value], new_target: Option<ObjRef>) -> JsResult<Value> {
        if !self.is_constructor(f) {
            return Err(self.type_error("not a constructor"));
        }
        let Value::Object(o) = f else { unreachable!() };
        if let ObjectKind::BoundFunction(_) = self.heap.obj(o).kind {
            // 10.4.1.2: the new target, if it is the bound function, becomes its target.
            let (target, _, args, nt) = self.unwrap_bound(o, args, Some(new_target.unwrap_or(o)));
            return self.construct(Value::Object(target), &args, nt);
        }
        if let ObjectKind::Function(_) = self.heap.obj(o).kind {
            if self.native_depth >= MAX_NATIVE_DEPTH {
                return Err(self.range_error("too much recursion"));
            }
            self.native_depth += 1;
            let r = self.construct_function(o, args, new_target.unwrap_or(o));
            self.native_depth -= 1;
            return r;
        }
        if self.is_proxy(o) {
            return self.proxy_construct(o, args, new_target.unwrap_or(o));
        }
        if let Some(r) = self.host_call(o, Value::Undefined, args, Some(new_target.unwrap_or(o))) {
            let v = r?;
            // 10.2.2 step 10's check, for a host's constructor: it must give an object.
            return if v.as_object().is_some() { Ok(v) } else { Err(self.type_error("the constructor did not return an object")) };
        }
        let ObjectKind::Native(n) = self.heap.obj(o).kind else { unreachable!() };
        if self.native_depth >= MAX_NATIVE_DEPTH {
            return Err(self.range_error("too much recursion"));
        }
        self.native_depth += 1;
        let back = self.enter_realm_of(o);
        let r = (n.call)(self, Value::Undefined, args, Some(new_target.unwrap_or(o)));
        self.switch_realm(back);
        self.native_depth -= 1;
        r
    }

    /// A new error object of the kind `proto` is the prototype of, with "message" (20.5.1.1).
    pub fn new_error(&mut self, proto: ObjRef, message: &str) -> Value {
        let e = self.new_object_of(Some(proto), ObjectKind::Error);
        let m = self.string(message);
        let km = self.names.message;
        self.heap.own_put(e, km, Attrs::data(true, false, true), PropValue::Data(m));
        Value::Object(e)
    }

    /// A TypeError to throw: `return Err(agent.type_error("..."))`.
    pub fn type_error(&mut self, message: &str) -> Value {
        self.new_error(self.intrinsics.type_error_prototype, message)
    }

    pub fn range_error(&mut self, message: &str) -> Value {
        self.new_error(self.intrinsics.range_error_prototype, message)
    }

    /// A safe point: collects if enough was allocated since the last time. `roots` are the
    /// values the caller still needs that no object or persistent root holds. `Err(OutOfMemory)`
    /// when what is alive is past the heap's limit: the caller stops the script (as browsers do,
    /// it is not an exception the script can catch).
    pub fn maybe_collect(&mut self, roots: &[Value]) -> Result<(), OutOfMemory> {
        if self.heap.wants_collection() {
            self.collect(roots);
            if self.heap.over_limit() {
                return Err(OutOfMemory);
            }
        }
        Ok(())
    }

    /// Collects now, keeping the realm, the persistent roots and `roots`.
    pub fn collect(&mut self, roots: &[Value]) {
        let mut own = self.own_roots();
        let mut ids = Vec::new();
        for (_, tracer) in &self.host.tracers {
            tracer(&mut crate::host::Tracer { out: &mut own, ids: &mut ids });
        }
        self.heap.resolve_ids(&mut ids, &mut own);
        self.heap.collect(roots, &mut |work| work.extend_from_slice(&own));
        for (o, host) in std::mem::take(&mut self.heap.dead_hosts) {
            host.finalize(o);
        }
    }

    fn own_roots(&self) -> Vec<Handle> {
        let s = &self.symbols;
        let n = &self.names;
        let mut out = vec![
            s.async_dispose.0,
            s.async_iterator.0,
            s.dispose.0,
            s.has_instance.0,
            s.is_concat_spreadable.0,
            s.iterator.0,
            s.match_.0,
            s.match_all.0,
            s.replace.0,
            s.search.0,
            s.species.0,
            s.split.0,
            s.to_primitive.0,
            s.to_string_tag.0,
            s.unscopables.0,
            s.intl_fallback.0,
            n.empty.0,
            self.root_shape.0,
        ];
        for k in [n.length, n.name, n.message, n.prototype, n.constructor, n.to_string, n.value_of] {
            k.trace(&mut out);
        }
        out.extend(self.intrinsics.list().iter().map(|o| o.0));
        out.extend(self.intrinsics.intl_fallback.map(|s| s.0));
        // The realms put aside: theirs are roots as long as the agent lives.
        for rec in self.realms.iter().flatten() {
            out.extend(rec.intrinsics.list().iter().map(|o| o.0));
            out.extend(rec.intrinsics.intl_fallback.map(|s| s.0));
            out.push(rec.realm.global_object.0);
            out.push(rec.realm.global_env.0);
        }
        for v in &self.kept_objects {
            v.trace(&mut out);
        }
        let epoch = self.heap.stats.collections + 1;
        for m in &self.modules.records {
            m.trace(epoch, &mut out);
        }
        for w in &self.async_waiters {
            out.push(w.buffer.0);
            out.push(w.promise.0);
        }
        for (s, sym) in &self.symbol_registry {
            out.push(s.0);
            out.push(sym.0);
        }
        self.vm.trace(self.heap.stats.collections + 1, &mut out);
        out
    }
}
