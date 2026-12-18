//! ECMAScript modules (16.2): Source Text Module Records, loading through the host, Link,
//! Evaluate with top-level await, module namespace exotic objects (10.4.6), `import()` and
//! `import.meta`.
//!
//! A module's code is compiled like a script's (`compile_module`), with its import and export
//! entries beside it ([`ModuleInfo`], 16.2.1.6.1 ParseModule). The host gives the text of a
//! module through [`ModuleHost`]: it turns a specifier and the importing module's key into a
//! key (a canonical path), and a key into source text; records are kept by key (the module
//! map), so a module imported twice is one record. Loading is synchronous: a dynamic
//! `import()` still links and runs its module in a later job, as the spec's promise-based
//! loading would.
//!
//! An imported name is an indirect binding (CreateImportBinding): its declarative binding in
//! the module's environment names the exporting module and the binding there, read through on
//! every access, so it sees the latest value and the exporting module's temporal dead zone.
//!
//! Linking, evaluation and the walks over star exports are written with explicit stacks:
//! module graphs of any depth do not grow the host's stack. ResolveExport recurses along
//! re-export chains with a bound (`MAX_RESOLVE_DEPTH`): past it the link fails with a
//! SyntaxError rather than overflowing.
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::bytecode::Code;
use super::env::{Binding, EnvKind};
use super::interp::{Frame, ScriptError, NO_REALM};
use crate::ast::*;
use crate::runtime::agent::{Agent, JsResult};
use crate::runtime::gc::{EnvRef, Handle, Heap, ObjRef, StrRef};
use crate::runtime::object::{ObjectKind, PropValue};
use crate::runtime::PropertyDescriptor;
use crate::runtime::shape::Attrs;
use crate::runtime::value::{PropertyKey, Value};

/// Re-export chains deeper than this fail to link (a SyntaxError), never overflow the stack.
const MAX_RESOLVE_DEPTH: usize = 2_000;

/// What the host does for modules (HostLoadImportedModule, 16.2.1.10).
pub trait ModuleHost: Send {
    /// The key of the module `specifier` names, imported from the module with key `referrer`
    /// (None: from a script). Err: the message of the TypeError the import fails with.
    fn resolve(&mut self, referrer: Option<&str>, specifier: &str) -> Result<String, String>;
    /// The source text of the module with this key.
    fn source(&mut self, key: &str) -> Result<String, String>;
}

/// A ModuleRequest Record (16.2.1.3.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub specifier: String,
    /// Import attributes, sorted by key.
    pub attributes: Vec<(String, String)>,
}

/// An ImportEntry (16.2.1.6, Table 63): `name` None is a namespace import (`* as x`).
#[derive(Debug)]
pub struct ImportEntry {
    pub request: usize,
    pub name: Option<String>,
    pub local: StrRef,
}

/// An ExportEntry with a ModuleRequest (an indirect export): `import` None is `* as name`.
#[derive(Debug)]
pub struct IndirectExport {
    pub export: String,
    pub request: usize,
    pub import: Option<String>,
}

/// A module's static records (16.2.1.6.1 ParseModule steps 4-11).
#[derive(Debug, Default)]
pub struct ModuleInfo {
    pub requests: Vec<Request>,
    pub imports: Vec<ImportEntry>,
    /// (export name, local binding name)
    pub local_exports: Vec<(String, StrRef)>,
    pub indirect_exports: Vec<IndirectExport>,
    /// The requests of `export * from`.
    pub star_exports: Vec<usize>,
}

impl ModuleInfo {
    fn trace(&self, out: &mut Vec<Handle>) {
        out.extend(self.imports.iter().map(|i| i.local.0));
        out.extend(self.local_exports.iter().map(|e| e.1 .0));
    }
}

fn export_name(n: &ModuleExportName) -> String {
    match n {
        ModuleExportName::Ident(i) => i.name.to_string(),
        ModuleExportName::Str(s, _) => String::from_utf16_lossy(s),
    }
}

fn add_request(requests: &mut Vec<Request>, source: &JsStr, attributes: &[ImportAttribute]) -> usize {
    let mut attrs: Vec<(String, String)> =
        attributes.iter().map(|a| (export_name(&a.key), String::from_utf16_lossy(&a.value.0))).collect();
    attrs.sort();
    let r = Request { specifier: String::from_utf16_lossy(source), attributes: attrs };
    match requests.iter().position(|x| *x == r) {
        Some(i) => i,
        None => {
            requests.push(r);
            requests.len() - 1
        }
    }
}

/// The import and export entries of a module (ParseModule steps 4-11).
pub(crate) fn module_info(heap: &mut Heap, program: &Program) -> ModuleInfo {
    let mut info = ModuleInfo::default();
    let mut candidates: Vec<(String, String)> = Vec::new();
    for s in &program.body {
        match &s.kind {
            StmtKind::Import(d) => {
                let req = add_request(&mut info.requests, &d.source.0, &d.attributes);
                if let Some(def) = &d.default {
                    info.imports.push(ImportEntry { request: req, name: Some("default".into()), local: heap.intern_str(&def.name) });
                }
                if let Some(ns) = &d.namespace {
                    info.imports.push(ImportEntry { request: req, name: None, local: heap.intern_str(&ns.name) });
                }
                for sp in &d.named {
                    info.imports.push(ImportEntry { request: req, name: Some(export_name(&sp.imported)), local: heap.intern_str(&sp.local.name) });
                }
            }
            StmtKind::Export(e) => match &**e {
                ExportDecl::Named { specifiers, source: None, .. } => {
                    for sp in specifiers {
                        candidates.push((export_name(&sp.exported), export_name(&sp.local)));
                    }
                }
                ExportDecl::Named { specifiers, source: Some(src), attributes } => {
                    let req = add_request(&mut info.requests, &src.0, attributes);
                    for sp in specifiers {
                        info.indirect_exports.push(IndirectExport { export: export_name(&sp.exported), request: req, import: Some(export_name(&sp.local)) });
                    }
                }
                ExportDecl::All { exported, source, attributes } => {
                    let req = add_request(&mut info.requests, &source.0, attributes);
                    match exported {
                        None => info.star_exports.push(req),
                        Some(n) => info.indirect_exports.push(IndirectExport { export: export_name(n), request: req, import: None }),
                    }
                }
                ExportDecl::Default(d) => {
                    let local = match &d.kind {
                        StmtKind::Function(f) => f.id.as_ref().map(|i| i.name.to_string()),
                        StmtKind::Class(c) => c.id.as_ref().map(|i| i.name.to_string()),
                        _ => None,
                    };
                    let local = local.unwrap_or_else(|| "*default*".to_string());
                    info.local_exports.push(("default".into(), heap.intern_str(&local)));
                }
                ExportDecl::Decl(d) => {
                    let mut names: Vec<&Ident> = Vec::new();
                    match &d.kind {
                        StmtKind::Var(v) => {
                            for dec in &v.decls {
                                dec.target.bound_names(&mut names);
                            }
                        }
                        StmtKind::Function(f) => names.extend(f.id.as_ref()),
                        StmtKind::Class(c) => names.extend(c.id.as_ref()),
                        _ => {}
                    }
                    for n in names {
                        let s = heap.intern_str(&n.name);
                        info.local_exports.push((n.name.to_string(), s));
                    }
                }
            },
            _ => {}
        }
    }
    // Step 10: `export { x }` of an imported x re-exports what x is bound to; of a namespace
    // import, the imported module's namespace (ImportName all), so two such re-exports of one
    // module are the same binding.
    for (export, local) in candidates {
        let l = heap.intern_str(&local);
        match info.imports.iter().find(|i| i.local == l) {
            Some(ImportEntry { request, name, .. }) => {
                info.indirect_exports.push(IndirectExport { export, request: *request, import: name.clone() })
            }
            None => info.local_exports.push((export, l)),
        }
    }
    info
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Unlinked,
    Linking,
    Linked,
    Evaluating,
    EvaluatingAsync,
    Evaluated,
}

/// [[AsyncEvaluationOrder]]: unset, the order it became async in, or done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncOrder {
    Unset,
    Order(u64),
    Done,
}

/// A Source Text Module Record (16.2.1.6), or a JSON module's synthetic one (`json`).
pub struct ModuleRecord {
    pub key: String,
    pub code: Option<Arc<Code>>,
    pub info: ModuleInfo,
    pub has_tla: bool,
    pub global_env: EnvRef,
    /// [[LoadedModules]], one per request once loaded.
    pub loaded: Vec<Option<usize>>,
    pub status: Status,
    pub env: Option<EnvRef>,
    pub namespace: Option<ObjRef>,
    pub meta: Option<ObjRef>,
    pub error: Option<Value>,
    pub dfs_index: usize,
    pub dfs_anc: usize,
    pub cycle_root: usize,
    pub async_order: AsyncOrder,
    /// [[TopLevelCapability]]'s promise.
    pub capability: Option<ObjRef>,
    pub async_parents: Vec<usize>,
    pub pending_deps: usize,
    /// A JSON module's value (its one export, "default").
    pub json: Option<Value>,
}

impl ModuleRecord {
    pub(crate) fn trace(&self, epoch: u64, out: &mut Vec<Handle>) {
        if let Some(c) = &self.code {
            c.trace(epoch, out);
        }
        self.info.trace(out);
        out.push(self.global_env.0);
        for v in [self.env.map(|e| e.0), self.namespace.map(|o| o.0), self.meta.map(|o| o.0), self.capability.map(|o| o.0)].into_iter().flatten() {
            out.push(v);
        }
        for v in [self.error, self.json].into_iter().flatten() {
            v.trace(out);
        }
    }
}

/// A ResolvedBinding Record (16.2.1.6.3), or null / ambiguous.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    Null,
    Ambiguous,
    /// The module and its binding's name; None: the module's namespace object.
    Binding(usize, Option<StrRef>),
}

/// A module namespace exotic object's slots (10.4.6): [[Module]] and [[Exports]] (sorted by
/// code units), each with its resolved binding.
pub struct NamespaceData {
    pub module: usize,
    pub exports: Vec<(PropertyKey, usize, Option<StrRef>)>,
}

impl NamespaceData {
    pub(crate) fn trace(&self, out: &mut Vec<Handle>) {
        for (k, _, b) in &self.exports {
            if let PropertyKey::String(s) = k {
                out.push(s.0);
            }
            if let Some(b) = b {
                out.push(b.0);
            }
        }
    }

    fn find(&self, key: PropertyKey) -> Option<(usize, Option<StrRef>)> {
        self.exports.iter().find(|e| e.0 == key).map(|e| (e.1, e.2))
    }
}

/// The modules of an agent: the records, the module map, and the host.
#[derive(Default)]
pub struct Modules {
    pub records: Vec<ModuleRecord>,
    pub map: HashMap<String, usize>,
    pub host: Option<Box<dyn ModuleHost>>,
    pub async_count: u64,
}

fn json_key() -> &'static str {
    "type"
}

impl Agent {
    /// Gives the agent its module host (what turns specifiers into keys and keys into text).
    pub fn set_module_host(&mut self, host: Box<dyn ModuleHost>) {
        self.modules.host = Some(host);
    }

    fn module(&self, m: usize) -> &ModuleRecord {
        &self.modules.records[m]
    }

    fn module_mut(&mut self, m: usize) -> &mut ModuleRecord {
        &mut self.modules.records[m]
    }

    /// ParseModule (16.2.1.6.1) of `source` as the module with `key`, kept in the module map.
    /// A parse error is ScriptError::Syntax.
    pub fn module_from_source(&mut self, key: &str, source: &str) -> Result<usize, ScriptError> {
        if let Some(&m) = self.modules.map.get(key) {
            return Ok(m);
        }
        let opts = crate::ParseOptions { max_stack_bytes: self.stack_left(), ..Default::default() };
        let program = crate::parse_module(source, &opts).map_err(ScriptError::Syntax)?;
        let info = module_info(&mut self.heap, &program);
        let mut code = super::compile::compile_module(&mut self.heap, &program).map_err(|u| ScriptError::Unsupported(u.0))?;
        super::compile::attach_source(&mut code, &std::sync::Arc::from(source));
        Ok(self.add_module(key, Some(code), info, None))
    }

    fn add_module(&mut self, key: &str, code: Option<Code>, info: ModuleInfo, json: Option<Value>) -> usize {
        let n = info.requests.len();
        let has_tla = code.as_ref().is_some_and(|c| c.is_async);
        let m = self.modules.records.len();
        let global_env = self.vm.realm.global_env;
        self.modules.records.push(ModuleRecord {
            key: key.to_string(),
            code: code.map(Arc::new),
            info,
            has_tla,
            global_env,
            loaded: vec![None; n],
            status: Status::Unlinked,
            env: None,
            namespace: None,
            meta: None,
            error: None,
            dfs_index: 0,
            dfs_anc: 0,
            cycle_root: m,
            async_order: AsyncOrder::Unset,
            capability: None,
            async_parents: Vec::new(),
            pending_deps: 0,
            json,
        });
        self.modules.map.insert(key.to_string(), m);
        m
    }

    /// HostLoadImportedModule (16.2.1.10) with this host's loading done at once: the record of
    /// the module `req` names from `referrer` (None: a script), parsed on first use. A parse
    /// error is a SyntaxError; one the host gives, a TypeError.
    fn host_load(&mut self, referrer: Option<usize>, req: &Request) -> JsResult<usize> {
        for (k, v) in &req.attributes {
            if k != json_key() {
                let msg = format!("Unsupported import attribute '{k}'");
                return Err(self.syntax_error(&msg));
            }
            if v != "json" && v != "text" {
                let msg = format!("Unsupported module type '{v}'");
                return Err(self.type_error(&msg));
            }
        }
        // `with { type: "json" }` or `"text"`: a synthetic module with one export, "default".
        let kind = req.attributes.first().map(|a| a.1.clone());
        let is_json = kind.is_some();
        let ref_key = referrer.map(|m| self.module(m).key.clone());
        let Some(host) = self.modules.host.as_mut() else {
            return Err(self.type_error("Cannot load modules: the host gives none"));
        };
        let key = match host.resolve(ref_key.as_deref(), &req.specifier) {
            Ok(k) => k,
            Err(e) => return Err(self.type_error(&e)),
        };
        let map_key = match &kind {
            Some(k) => format!("{key}\u{0}{k}"),
            None => key.clone(),
        };
        if let Some(&m) = self.modules.map.get(&map_key) {
            return Ok(m);
        }
        let source = match self.modules.host.as_mut().map(|h| h.source(&key)) {
            Some(Ok(s)) => s,
            Some(Err(e)) => return Err(self.type_error(&e)),
            None => unreachable!(),
        };
        if is_json {
            // ParseJSONModule (16.2.1.8.x): a synthetic module whose default is JSON.parse's;
            // a text module's is the text itself.
            let text = self.string(&source);
            if kind.as_deref() == Some("text") {
                let info = ModuleInfo { local_exports: vec![("default".into(), self.heap.intern_str("default"))], ..Default::default() };
                return Ok(self.add_module(&map_key, None, info, Some(text)));
            }
            let g = self.vm.realm.global_object;
            let kj = self.heap.key("JSON");
            let json = self.get_prop(g, kj)?;
            let kp = self.heap.key("parse");
            let parse = match json {
                Value::Object(j) => self.get_prop(j, kp)?,
                _ => Value::Undefined,
            };
            let v = self.call(parse, Value::Undefined, &[text])?;
            let info = ModuleInfo { local_exports: vec![("default".into(), self.heap.intern_str("default"))], ..Default::default() };
            return Ok(self.add_module(&map_key, None, info, Some(v)));
        }
        match self.module_from_source(&key, &source) {
            Ok(m) => Ok(m),
            Err(ScriptError::Syntax(e)) => {
                let msg = format!("{key}: {}", e.message);
                Err(self.syntax_error(&msg))
            }
            Err(ScriptError::Unsupported(u)) => Err(self.abort_unsupported(u)),
            Err(ScriptError::Thrown(v)) => Err(v),
            Err(ScriptError::Aborted(w)) => Err(self.range_error(&w)),
        }
    }

    /// LoadRequestedModules (16.2.1.5.1): every module the graph from `root` imports, loaded.
    pub fn load_requested_modules(&mut self, root: usize) -> JsResult<()> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut work = vec![root];
        seen.insert(root);
        while let Some(m) = work.pop() {
            for i in 0..self.module(m).loaded.len() {
                let r = match self.module(m).loaded[i] {
                    Some(r) => r,
                    None => {
                        let req = self.module(m).info.requests[i].clone();
                        let r = self.host_load(Some(m), &req)?;
                        self.module_mut(m).loaded[i] = Some(r);
                        r
                    }
                };
                if seen.insert(r) {
                    work.push(r);
                }
            }
        }
        Ok(())
    }

    fn imported(&self, m: usize, request: usize) -> usize {
        self.module(m).loaded[request].expect("loaded before linking")
    }

    /// GetExportedNames (16.2.1.6.2): the module's own export names, then those of the
    /// modules its star exports reach (but "default"), each once.
    pub(crate) fn exported_names(&self, root: usize) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let mut seen_names: HashSet<String> = HashSet::new();
        let mut star_set: HashSet<usize> = HashSet::new();
        // Depth first in the spec's order: (module, whether it is the root).
        let mut work: Vec<(usize, bool)> = vec![(root, true)];
        while let Some((m, is_root)) = work.pop() {
            if !star_set.insert(m) {
                continue;
            }
            let r = self.module(m);
            for n in r.info.local_exports.iter().map(|e| &e.0).chain(r.info.indirect_exports.iter().map(|e| &e.export)) {
                if (is_root || n != "default") && seen_names.insert(n.clone()) {
                    names.push(n.clone());
                }
            }
            for &req in r.info.star_exports.iter().rev() {
                work.push((self.imported(m, req), false));
            }
        }
        names
    }

    /// ResolveExport (16.2.1.6.3).
    pub(crate) fn resolve_export(&mut self, m: usize, name: &str) -> Resolution {
        let mut set = Vec::new();
        self.resolve_export_in(m, name, &mut set)
    }

    fn resolve_export_in(&mut self, m: usize, name: &str, set: &mut Vec<(usize, String)>) -> Resolution {
        if set.iter().any(|(sm, sn)| *sm == m && sn == name) {
            return Resolution::Null;
        }
        if set.len() > MAX_RESOLVE_DEPTH {
            return Resolution::Ambiguous;
        }
        set.push((m, name.to_string()));
        if let Some(&(_, local)) = self.module(m).info.local_exports.iter().find(|e| e.0 == name) {
            return Resolution::Binding(m, Some(local));
        }
        if let Some(e) = self.module(m).info.indirect_exports.iter().find(|e| e.export == name) {
            let (request, import) = (e.request, e.import.clone());
            let imported = self.imported(m, request);
            return match import {
                None => Resolution::Binding(imported, None),
                Some(i) => self.resolve_export_in(imported, &i, set),
            };
        }
        if name == "default" {
            return Resolution::Null;
        }
        let mut star = Resolution::Null;
        let stars = self.module(m).info.star_exports.clone();
        for req in stars {
            let imported = self.imported(m, req);
            let r = self.resolve_export_in(imported, name, set);
            match r {
                Resolution::Ambiguous => return Resolution::Ambiguous,
                Resolution::Null => {}
                Resolution::Binding(..) => {
                    if star == Resolution::Null {
                        star = r;
                    } else if star != r {
                        return Resolution::Ambiguous;
                    }
                }
            }
        }
        star
    }

    /// GetModuleNamespace (16.2.1.11).
    pub(crate) fn module_namespace(&mut self, m: usize) -> ObjRef {
        if let Some(ns) = self.module(m).namespace {
            return ns;
        }
        let names = self.exported_names(m);
        let mut exports: Vec<(Vec<u16>, usize, Option<StrRef>)> = Vec::new();
        for n in names {
            if let Resolution::Binding(t, b) = self.resolve_export(m, &n) {
                exports.push((n.encode_utf16().collect(), t, b));
            }
        }
        exports.sort_by(|a, b| a.0.cmp(&b.0));
        let exports = exports.into_iter().map(|(u, t, b)| (self.heap.key(&String::from_utf16_lossy(&u)), t, b)).collect();
        let ns = self.new_object_of(None, ObjectKind::Namespace(Box::new(NamespaceData { module: m, exports })));
        let tag = PropertyKey::Symbol(self.symbols.to_string_tag);
        let v = self.string("Module");
        self.heap.own_put(ns, tag, Attrs::data(false, false, false), PropValue::Data(v));
        self.heap.obj_mut(ns).extensible = false;
        self.module_mut(m).namespace = Some(ns);
        ns
    }

    // ------------------------------------------------------------------ Link (16.2.1.5.2)

    /// Link(): InnerModuleLinking over the graph from `root`, with an explicit stack.
    pub fn link_module(&mut self, root: usize) -> JsResult<()> {
        let mut stack: Vec<usize> = Vec::new();
        let r = self.inner_link(root, &mut stack);
        if let Err(e) = r {
            for m in stack {
                self.module_mut(m).status = Status::Unlinked;
            }
            if self.module(root).status == Status::Linking {
                self.module_mut(root).status = Status::Unlinked;
            }
            return Err(e);
        }
        Ok(())
    }

    fn inner_link(&mut self, root: usize, stack: &mut Vec<usize>) -> JsResult<()> {
        let mut index = 0usize;
        let mut work: Vec<(usize, usize)> = Vec::new();
        let enter = |a: &mut Agent, m: usize, index: &mut usize, stack: &mut Vec<usize>, work: &mut Vec<(usize, usize)>| -> bool {
            if a.module(m).status != Status::Unlinked {
                return false;
            }
            let r = a.module_mut(m);
            r.status = Status::Linking;
            r.dfs_index = *index;
            r.dfs_anc = *index;
            *index += 1;
            stack.push(m);
            work.push((m, 0));
            true
        };
        enter(self, root, &mut index, stack, &mut work);
        while let Some(&(m, i)) = work.last() {
            if i < self.module(m).loaded.len() {
                work.last_mut().unwrap().1 += 1;
                let r = self.imported(m, i);
                if !enter(self, r, &mut index, stack, &mut work) && self.module(r).status == Status::Linking {
                    let a = self.module(r).dfs_anc;
                    let rm = self.module_mut(m);
                    rm.dfs_anc = rm.dfs_anc.min(a);
                }
                continue;
            }
            work.pop();
            self.initialize_environment(m)?;
            if self.module(m).dfs_anc == self.module(m).dfs_index {
                while let Some(x) = stack.pop() {
                    self.module_mut(x).status = Status::Linked;
                    if x == m {
                        break;
                    }
                }
            }
            if let Some(&(p, _)) = work.last() {
                if self.module(m).status == Status::Linking {
                    let a = self.module(m).dfs_anc;
                    let pm = self.module_mut(p);
                    pm.dfs_anc = pm.dfs_anc.min(a);
                }
            }
        }
        Ok(())
    }

    /// InitializeEnvironment (16.2.1.6.4).
    fn initialize_environment(&mut self, m: usize) -> JsResult<()> {
        let n_indirect = self.module(m).info.indirect_exports.len();
        for i in 0..n_indirect {
            let name = self.module(m).info.indirect_exports[i].export.clone();
            if !matches!(self.resolve_export(m, &name), Resolution::Binding(..)) {
                let msg = format!("The requested module does not provide an export named '{name}' unambiguously");
                return Err(self.syntax_error(&msg));
            }
        }
        let outer = self.module(m).global_env;
        let env = self.heap.alloc_env(Some(outer), EnvKind::Module { module: m as u32 });
        self.module_mut(m).env = Some(env);
        if let Some(v) = self.module(m).json {
            // A JSON module: its one binding, initialized (it has no code).
            let n = self.heap.intern_str("default");
            self.env_create_immutable(env, n, true);
            self.env_initialize(env, n, v)?;
            return Ok(());
        }
        let n_imports = self.module(m).info.imports.len();
        for i in 0..n_imports {
            let (request, name, local) = {
                let e = &self.module(m).info.imports[i];
                (e.request, e.name.clone(), e.local)
            };
            let imported = self.imported(m, request);
            let target = match name {
                None => Resolution::Binding(imported, None),
                Some(n) => match self.resolve_export(imported, &n) {
                    r @ Resolution::Binding(..) => r,
                    _ => {
                        let msg = format!("The requested module does not provide an export named '{n}'");
                        return Err(self.syntax_error(&msg));
                    }
                },
            };
            match target {
                Resolution::Binding(t, None) => {
                    let ns = self.module_namespace(t);
                    self.env_create_immutable(env, local, true);
                    self.env_initialize(env, local, Value::Object(ns))?;
                }
                Resolution::Binding(t, Some(b)) => {
                    self.heap.env_mut(env).bindings.insert(
                        local,
                        Binding { value: Some(Value::Undefined), mutable: false, strict: true, deletable: false, import: Some((t as u32, b)) },
                    );
                }
                _ => unreachable!(),
            }
        }
        let code = self.module(m).code.clone().expect("a source text module");
        let d = &code.decls;
        for &n in &d.vars {
            if !self.heap.env(env).bindings.contains_key(&n) {
                self.env_create_mutable(env, n, false);
                self.env_initialize(env, n, Value::Undefined)?;
            }
        }
        for &(n, is_const) in &d.lexicals {
            if is_const {
                self.env_create_immutable(env, n, true);
            } else {
                self.env_create_mutable(env, n, false);
            }
        }
        for &(n, idx) in &d.functions {
            let f = self.make_function(code.functions[idx as usize].clone(), env);
            if !self.heap.env(env).bindings.contains_key(&n) {
                self.env_create_mutable(env, n, false);
            }
            self.env_initialize(env, n, Value::Object(f))?;
        }
        Ok(())
    }

    // ------------------------------------------------------------------ Evaluate (16.2.1.5.3)

    /// Evaluate(): the promise of the evaluation of the graph from `root` (linked).
    pub fn evaluate_module(&mut self, root: usize) -> ObjRef {
        let mut module = root;
        if matches!(self.module(module).status, Status::EvaluatingAsync | Status::Evaluated) {
            module = self.module(module).cycle_root;
        }
        if let Some(p) = self.module(module).capability {
            return p;
        }
        let p = self.new_promise(None);
        self.module_mut(module).capability = Some(p);
        let mut stack: Vec<usize> = Vec::new();
        match self.inner_evaluate(module, &mut stack) {
            Err(e) => {
                for m in stack {
                    let r = self.module_mut(m);
                    r.status = Status::Evaluated;
                    r.error = Some(e);
                }
                if self.module(module).error.is_none() {
                    let r = self.module_mut(module);
                    r.status = Status::Evaluated;
                    r.error = Some(e);
                }
                self.reject_promise(p, e);
            }
            Ok(()) => {
                if self.module(module).async_order == AsyncOrder::Unset {
                    self.resolve_promise(p, Value::Undefined);
                }
            }
        }
        p
    }

    /// InnerModuleEvaluation with an explicit stack: each entry is a module and the request it
    /// goes on with.
    fn inner_evaluate(&mut self, root: usize, stack: &mut Vec<usize>) -> JsResult<()> {
        let mut index = 0usize;
        let mut work: Vec<(usize, usize)> = Vec::new();
        // Enters `m`: Ok(true) when it was pushed, Ok(false) when already done or under way.
        fn enter(a: &mut Agent, m: usize, index: &mut usize, stack: &mut Vec<usize>, work: &mut Vec<(usize, usize)>) -> JsResult<bool> {
            match a.module(m).status {
                Status::EvaluatingAsync | Status::Evaluated => {
                    return match a.module(m).error {
                        Some(e) => Err(e),
                        None => Ok(false),
                    };
                }
                Status::Evaluating => return Ok(false),
                _ => {}
            }
            let r = a.module_mut(m);
            r.status = Status::Evaluating;
            r.dfs_index = *index;
            r.dfs_anc = *index;
            r.pending_deps = 0;
            *index += 1;
            stack.push(m);
            work.push((m, 0));
            Ok(true)
        }
        // After a required module: steps 11.c-d.
        fn after(a: &mut Agent, m: usize, r: usize) -> JsResult<()> {
            let mut required = r;
            if a.module(required).status == Status::Evaluating {
                let x = a.module(required).dfs_anc;
                let rm = a.module_mut(m);
                rm.dfs_anc = rm.dfs_anc.min(x);
            } else {
                required = a.module(required).cycle_root;
                if let Some(e) = a.module(required).error {
                    return Err(e);
                }
            }
            if matches!(a.module(required).async_order, AsyncOrder::Order(_)) {
                a.module_mut(m).pending_deps += 1;
                a.module_mut(required).async_parents.push(m);
            }
            Ok(())
        }
        enter(self, root, &mut index, stack, &mut work)?;
        while let Some(&(m, i)) = work.last() {
            if i < self.module(m).loaded.len() {
                work.last_mut().unwrap().1 += 1;
                let r = self.imported(m, i);
                if !enter(self, r, &mut index, stack, &mut work)? {
                    after(self, m, r)?;
                }
                continue;
            }
            work.pop();
            if self.module(m).pending_deps > 0 || self.module(m).has_tla {
                let order = self.modules.async_count;
                self.modules.async_count += 1;
                self.module_mut(m).async_order = AsyncOrder::Order(order);
                if self.module(m).pending_deps == 0 {
                    self.execute_async_module(m);
                }
            } else {
                self.execute_module(m)?;
            }
            if self.module(m).dfs_anc == self.module(m).dfs_index {
                while let Some(x) = stack.pop() {
                    let st = if self.module(x).async_order == AsyncOrder::Unset { Status::Evaluated } else { Status::EvaluatingAsync };
                    let r = self.module_mut(x);
                    r.status = st;
                    r.cycle_root = m;
                    if x == m {
                        break;
                    }
                }
            }
            if let Some(&(p, _)) = work.last() {
                after(self, p, m)?;
            }
        }
        Ok(())
    }

    /// ExecuteModule (16.2.1.6.5): runs the module's body in its environment. For a module
    /// with top-level await, the promise its body settles.
    fn execute_module(&mut self, m: usize) -> JsResult<Value> {
        let Some(code) = self.module(m).code.clone() else { return Ok(Value::Undefined) };
        let env = self.module(m).env.expect("linked");
        if self.vm.frames.is_empty() {
            self.vm.stack_base = super::compile::stack_addr();
        }
        self.check_native_stack()?;
        let base = self.vm.frames.len();
        let sp = self.vm.stack.len();
        self.push_frame(Frame {
            code,
            pc: 0,
            base: sp,
            env,
            var_env: env,
            scopes: 0,
            function: None,
            args: Vec::new(),
            completion: Value::Undefined,
            construct_this: None,
            generator: None,
            prev_realm: NO_REALM,
        });
        self.run(base)
    }

    /// ExecuteAsyncModule (16.2.1.5.3.4).
    fn execute_async_module(&mut self, m: usize) {
        let r = self.execute_module(m);
        let p = match r {
            Ok(Value::Object(p)) if self.is_promise(Value::Object(p)) => p,
            Ok(_) => {
                let p = self.new_promise(None);
                self.resolve_promise(p, Value::Undefined);
                p
            }
            Err(e) => {
                let p = self.new_promise(None);
                self.reject_promise(p, e);
                p
            }
        };
        let on_ok = self.new_closure(async_fulfilled_fn, vec![Value::Number(m as f64)], 0);
        let on_err = self.new_closure(async_rejected_fn, vec![Value::Number(m as f64)], 1);
        use crate::builtins::promise::ReactionHandler;
        self.perform_promise_then(p, ReactionHandler::Js(Value::Object(on_ok)), ReactionHandler::Js(Value::Object(on_err)), None);
    }

    /// AsyncModuleExecutionFulfilled (16.2.1.5.3.6).
    fn async_module_fulfilled(&mut self, module: usize) {
        if self.module(module).status == Status::Evaluated {
            return;
        }
        {
            let r = self.module_mut(module);
            r.async_order = AsyncOrder::Done;
            r.status = Status::Evaluated;
        }
        if let Some(p) = self.module(module).capability {
            self.resolve_promise(p, Value::Undefined);
        }
        let mut exec = self.gather_available_ancestors(module);
        exec.sort_by_key(|&m| match self.module(m).async_order {
            AsyncOrder::Order(o) => o,
            _ => u64::MAX,
        });
        for m in exec {
            if self.module(m).status == Status::Evaluated {
                continue;
            }
            if self.module(m).has_tla {
                self.execute_async_module(m);
            } else {
                match self.execute_module(m) {
                    Err(e) => self.async_module_rejected(m, e),
                    Ok(_) => {
                        let r = self.module_mut(m);
                        r.async_order = AsyncOrder::Done;
                        r.status = Status::Evaluated;
                        if let Some(p) = self.module(m).capability {
                            self.resolve_promise(p, Value::Undefined);
                        }
                    }
                }
            }
        }
    }

    /// GatherAvailableAncestors (16.2.1.5.3.5), with a work list.
    fn gather_available_ancestors(&mut self, module: usize) -> Vec<usize> {
        let mut exec: Vec<usize> = Vec::new();
        let mut work = vec![module];
        while let Some(x) = work.pop() {
            let parents = self.module(x).async_parents.clone();
            for m in parents {
                let root = self.module(m).cycle_root;
                if exec.contains(&m) || self.module(root).error.is_some() {
                    continue;
                }
                let r = self.module_mut(m);
                r.pending_deps = r.pending_deps.saturating_sub(1);
                if r.pending_deps == 0 {
                    exec.push(m);
                    if !self.module(m).has_tla {
                        work.push(m);
                    }
                }
            }
        }
        exec
    }

    /// AsyncModuleExecutionRejected (16.2.1.5.3.7): the module's own capability is rejected
    /// before its parents are, depth first as the spec's recursion goes.
    fn async_module_rejected(&mut self, module: usize, error: Value) {
        let mut work: Vec<usize> = vec![module];
        while let Some(m) = work.pop() {
            if self.module(m).status == Status::Evaluated {
                continue;
            }
            {
                let r = self.module_mut(m);
                r.error = Some(error);
                r.status = Status::Evaluated;
                r.async_order = AsyncOrder::Done;
            }
            if let Some(p) = self.module(m).capability {
                self.reject_promise(p, error);
            }
            let parents = self.module(m).async_parents.clone();
            for p in parents.into_iter().rev() {
                work.push(p);
            }
        }
    }

    // ------------------------------------------------------------------ hosts and import()

    /// The module whose code runs in `env` (its environment chain's module record), if any:
    /// GetActiveScriptOrModule for a referrer.
    pub(crate) fn module_of_env(&self, env: EnvRef) -> Option<usize> {
        let mut e = Some(env);
        while let Some(x) = e {
            if let EnvKind::Module { module } = self.heap.env(x).kind {
                return Some(module as usize);
            }
            e = self.heap.env(x).outer;
        }
        None
    }

    /// import.meta (13.3.12.1): the module's object, made once, with a null prototype.
    pub(crate) fn import_meta(&mut self, env: EnvRef) -> Value {
        let Some(m) = self.module_of_env(env) else { return Value::Undefined };
        if let Some(o) = self.module(m).meta {
            return Value::Object(o);
        }
        let o = self.new_object(None);
        self.module_mut(m).meta = Some(o);
        Value::Object(o)
    }

    /// EvaluateImportCall (13.3.10.1) from code running in `env`: the promise of the module's
    /// namespace.
    pub(crate) fn import_call(&mut self, env: EnvRef, specifier: Value, options: Value) -> Value {
        let p = self.new_promise(None);
        let referrer = self.module_of_env(env);
        let r = (|| -> JsResult<usize> {
            let s = self.to_string(specifier)?;
            let spec = self.heap.to_rust_string(s);
            let mut attributes: Vec<(String, String)> = Vec::new();
            if !options.is_undefined() {
                let Value::Object(o) = options else {
                    return Err(self.type_error("The second argument of import() must be an object"));
                };
                let kw = self.heap.key("with");
                let with = self.get_prop(o, kw)?;
                if !with.is_undefined() {
                    let Value::Object(w) = with else {
                        return Err(self.type_error("The 'with' option of import() must be an object"));
                    };
                    for k in self.own_property_keys(w)? {
                        let PropertyKey::Symbol(_) = k else {
                            let Some(d) = self.get_own_property(w, k)? else { continue };
                            if d.enumerable != Some(true) {
                                continue;
                            }
                            let v = self.get_prop(w, k)?;
                            let Value::String(vs) = v else {
                                return Err(self.type_error("Import attribute values must be strings"));
                            };
                            let kv = self.heap.key_to_value(k);
                            let ks = self.to_string(kv)?;
                            attributes.push((self.heap.to_rust_string(ks), self.heap.to_rust_string(vs)));
                            continue;
                        };
                    }
                }
            }
            for (k, _) in &attributes {
                if k != json_key() {
                    let msg = format!("Unsupported import attribute '{k}'");
                    return Err(self.syntax_error(&msg));
                }
            }
            attributes.sort();
            let req = Request { specifier: spec, attributes };
            let m = self.host_load(referrer, &req)?;
            self.load_requested_modules(m)?;
            Ok(m)
        })();
        match r {
            Err(e) => self.reject_promise(p, e),
            Ok(m) => {
                // ContinueDynamicImport: link and evaluate once the (done) load's promise has
                // been reacted to, in a job.
                let loaded = self.new_promise(None);
                self.resolve_promise(loaded, Value::Undefined);
                let go = self.new_closure(dynamic_link_fn, vec![Value::Number(m as f64), Value::Object(p)], 0);
                use crate::builtins::promise::ReactionHandler;
                self.perform_promise_then(loaded, ReactionHandler::Js(Value::Object(go)), ReactionHandler::Empty, None);
            }
        }
        Value::Object(p)
    }

    /// A host's run of the module with `key` and `source` (the entry of a program): parse,
    /// load, link, evaluate, and run the jobs. Ok: the evaluation's promise (fulfilled, or
    /// still pending when it waits on something outside). A module throwing (or its promise
    /// rejected once the jobs have run) is `Thrown`; loading and linking errors too.
    pub fn run_module(&mut self, key: &str, source: &str) -> Result<Value, ScriptError> {
        let m = self.module_from_source(key, source)?;
        let r = self.load_requested_modules(m).and_then(|_| self.link_module(m));
        if let Err(e) = r {
            return Err(self.module_error(e));
        }
        let p = self.evaluate_module(m);
        if self.vm.frames.is_empty() {
            self.run_jobs();
        }
        if let Some(u) = self.vm.unsupported.take() {
            self.vm.aborting = false;
            return Err(ScriptError::Unsupported(u));
        }
        self.vm.aborting = false;
        match &self.heap.obj(p).kind {
            ObjectKind::Promise(d) if matches!(d.state, crate::builtins::promise::PromiseState::Rejected) => Err(ScriptError::Thrown(d.result)),
            _ => Ok(Value::Object(p)),
        }
    }

    fn module_error(&mut self, e: Value) -> ScriptError {
        if let Some(u) = self.vm.unsupported.take() {
            self.vm.aborting = false;
            return ScriptError::Unsupported(u);
        }
        ScriptError::Thrown(e)
    }

    // ------------------------------------------------------------------ namespace objects

    pub(crate) fn namespace_data(&self, o: ObjRef) -> Option<&NamespaceData> {
        match &self.heap.obj(o).kind {
            ObjectKind::Namespace(d) => Some(d),
            _ => None,
        }
    }

    /// [[Get]] of a namespace's export (10.4.6.8 steps 3-12).
    pub(crate) fn namespace_get(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<Option<Value>> {
        let Some(d) = self.namespace_data(o) else { return Ok(None) };
        let Some((t, b)) = d.find(key) else { return Ok(None) };
        match b {
            None => Ok(Some(Value::Object(self.module_namespace(t)))),
            Some(name) => {
                let Some(env) = self.module(t).env else {
                    let n = self.heap.to_rust_string(name);
                    return Err(self.reference_error(&format!("Cannot access '{n}' before initialization")));
                };
                Ok(Some(self.env_get_value(env, name, true)?))
            }
        }
    }

    /// [[GetOwnProperty]] (10.4.6.4) of a string key.
    pub(crate) fn namespace_own(&mut self, o: ObjRef, key: PropertyKey) -> JsResult<Option<PropertyDescriptor>> {
        Ok(self.namespace_get(o, key)?.map(|v| PropertyDescriptor::data(v, true, true, false)))
    }

    /// [[DefineOwnProperty]] (10.4.6.6) of a string key.
    pub(crate) fn namespace_define(&mut self, o: ObjRef, key: PropertyKey, desc: PropertyDescriptor) -> JsResult<bool> {
        let Some(current) = self.namespace_own(o, key)? else { return Ok(false) };
        if desc.configurable == Some(true) || desc.enumerable == Some(false) || desc.is_accessor() || desc.writable == Some(false) {
            return Ok(false);
        }
        if let Some(v) = desc.value {
            let c = current.value.unwrap_or(Value::Undefined);
            return Ok(self.same_value(v, c));
        }
        Ok(true)
    }

    /// Whether a string key is one of the namespace's exports.
    pub(crate) fn namespace_has(&self, o: ObjRef, key: PropertyKey) -> bool {
        self.namespace_data(o).is_some_and(|d| d.find(key).is_some())
    }

    pub(crate) fn namespace_keys(&self, o: ObjRef) -> Vec<PropertyKey> {
        self.namespace_data(o).map(|d| d.exports.iter().map(|e| e.0).collect()).unwrap_or_default()
    }
}

fn slot_index(agent: &Agent, f: ObjRef, i: usize) -> Value {
    match &agent.heap.obj(f).kind {
        ObjectKind::Closure(c) => c.slots.get(i).copied().unwrap_or(Value::Undefined),
        _ => Value::Undefined,
    }
}

fn slot_module(agent: &Agent, f: ObjRef) -> usize {
    match slot_index(agent, f, 0) {
        Value::Number(n) => n as usize,
        _ => 0,
    }
}

fn async_fulfilled_fn(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let m = slot_module(agent, f);
    agent.async_module_fulfilled(m);
    Ok(Value::Undefined)
}

fn async_rejected_fn(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let m = slot_module(agent, f);
    let e = args.first().copied().unwrap_or(Value::Undefined);
    agent.async_module_rejected(m, e);
    Ok(Value::Undefined)
}

/// ContinueDynamicImport's linkAndEvaluateClosure (16.2.1.9 step 6).
fn dynamic_link_fn(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let m = slot_module(agent, f);
    let Value::Object(p) = slot_index(agent, f, 1) else { return Ok(Value::Undefined) };
    if let Err(e) = agent.link_module(m) {
        agent.reject_promise(p, e);
        return Ok(Value::Undefined);
    }
    let ev = agent.evaluate_module(m);
    let ok = agent.new_closure(dynamic_done_fn, vec![Value::Number(m as f64), Value::Object(p)], 0);
    let err = agent.new_closure(dynamic_fail_fn, vec![Value::Number(m as f64), Value::Object(p)], 1);
    use crate::builtins::promise::ReactionHandler;
    agent.perform_promise_then(ev, ReactionHandler::Js(Value::Object(ok)), ReactionHandler::Js(Value::Object(err)), None);
    Ok(Value::Undefined)
}

fn dynamic_done_fn(agent: &mut Agent, f: ObjRef, _: Value, _: &[Value]) -> JsResult<Value> {
    let m = slot_module(agent, f);
    let Value::Object(p) = slot_index(agent, f, 1) else { return Ok(Value::Undefined) };
    let ns = agent.module_namespace(m);
    agent.resolve_promise(p, Value::Object(ns));
    Ok(Value::Undefined)
}

fn dynamic_fail_fn(agent: &mut Agent, f: ObjRef, _: Value, args: &[Value]) -> JsResult<Value> {
    let Value::Object(p) = slot_index(agent, f, 1) else { return Ok(Value::Undefined) };
    agent.reject_promise(p, args.first().copied().unwrap_or(Value::Undefined));
    Ok(Value::Undefined)
}
