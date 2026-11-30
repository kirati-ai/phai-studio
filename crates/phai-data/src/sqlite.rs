//! SQLite: a database in a file. By default through the SQLite library itself (rusqlite, the
//! library built in); a program may hand files to an engine of its own instead
//! ([`set_file_engine`]) - Phai Database Studio hands them to phai-sql, which also opens files
//! encrypted as SQLCipher 4 does. Statements run one after another; each result kept as text, as
//! the grid shows it.

use std::sync::{Arc, RwLock};

use rusqlite::types::ValueRef;

use crate::wire::Result1;

/// What opens a database file (`Kind::Sqlite`).
pub trait FileEngine: Send + Sync {
    /// Which engine and version, the file opened (and made, when it is new) to be sure:
    /// `SQLite 3.46.0`.
    fn version(&self, path: &str, password: &str) -> Result<String, String>;
    /// The file opened (made when it is new); `password` its key when it is not empty.
    fn open(&self, path: &str, password: &str) -> Result<Box<dyn FileSession>, String>;
}

/// A file held open - for one call, or for a transaction's statements.
pub trait FileSession {
    /// Every statement of `sql`, in order, and each one's result; `true` when more than `max`
    /// rows came and the rest were left.
    fn query(&mut self, sql: &str, max: usize) -> Result<Vec<(Result1, bool)>, String>;
    /// One statement with `?` marks and `params` in their places.
    fn execute(&mut self, sql: &str, params: &[Option<&str>], max: usize) -> Result<(Result1, bool), String>;
    /// As [`FileSession::query`], but what ran before a statement that failed is kept: the
    /// results so far, and the error. By default all or nothing.
    fn query_each(&mut self, sql: &str, max: usize) -> (Vec<(Result1, bool)>, Option<String>) {
        match self.query(sql, max) {
            Ok(v) => (v, None),
            Err(e) => (Vec::new(), Some(e)),
        }
    }
    /// The plan chosen for `sql`: a step a line with its depth. By default SQLite's
    /// EXPLAIN QUERY PLAN, its rows' parents made depths.
    fn plan(&mut self, sql: &str) -> Result<Vec<(usize, String)>, String> {
        let rows = self.query(&format!("EXPLAIN QUERY PLAN {sql}"), usize::MAX)?.into_iter().next().map(|(r, _)| r.rows).unwrap_or_default();
        Ok(depths_of(&rows.into_iter().map(|r| r.into_iter().map(|v| v.unwrap_or_default()).collect()).collect::<Vec<Vec<String>>>()))
    }
}

/// EXPLAIN QUERY PLAN's rows (id, parent, notused, detail) as depths: a row's depth is one more
/// than its parent's.
pub fn depths_of(rows: &[Vec<String>]) -> Vec<(usize, String)> {
    let mut depth_of: Vec<(String, usize)> = Vec::new();
    let mut out = Vec::new();
    for r in rows {
        let (id, parent, detail) = (r.first().cloned().unwrap_or_default(), r.get(1).cloned().unwrap_or_default(), r.get(3).cloned().unwrap_or_default());
        let d = depth_of.iter().find(|(i, _)| *i == parent).map(|(_, d)| d + 1).unwrap_or(0);
        depth_of.push((id, d));
        out.push((d, detail));
    }
    out
}

static ENGINE: RwLock<Option<Arc<dyn FileEngine>>> = RwLock::new(None);

/// Files opened by `engine` from now on, in place of the SQLite library built in.
pub fn set_file_engine(engine: impl FileEngine + 'static) {
    *ENGINE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(engine));
}

fn engine() -> Arc<dyn FileEngine> {
    ENGINE.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_else(|| Arc::new(BuiltIn))
}

/// The SQLite library built in.
struct BuiltIn;

struct BuiltInSession(rusqlite::Connection);

fn err(e: rusqlite::Error) -> String {
    e.to_string()
}

fn open_builtin(path: &str, password: &str) -> Result<rusqlite::Connection, String> {
    if !password.is_empty() {
        return Err("the SQLite library built in can't open an encrypted file".into());
    }
    rusqlite::Connection::open(path).map_err(err)
}

impl FileEngine for BuiltIn {
    fn version(&self, path: &str, password: &str) -> Result<String, String> {
        let c = open_builtin(path, password)?;
        c.query_row("SELECT sqlite_version()", [], |r| r.get::<_, String>(0)).map_err(err)
    }

    fn open(&self, path: &str, password: &str) -> Result<Box<dyn FileSession>, String> {
        Ok(Box::new(BuiltInSession(open_builtin(path, password)?)))
    }
}

fn text(v: ValueRef) -> Option<String> {
    match v {
        ValueRef::Null => None,
        ValueRef::Integer(i) => Some(i.to_string()),
        ValueRef::Real(f) => Some(f.to_string()),
        ValueRef::Text(t) => Some(String::from_utf8_lossy(t).to_string()),
        ValueRef::Blob(b) => Some(format!("0x{}", b.iter().map(|x| format!("{x:02X}")).collect::<String>())),
    }
}

fn run(stmt: &mut rusqlite::Statement, params: &[Option<&str>], max: usize) -> Result<(Result1, bool), String> {
    let values = rusqlite::params_from_iter(params.iter().map(|p| p.map(str::to_string)));
    let n = stmt.column_count();
    if n == 0 {
        let affected = stmt.execute(values).map_err(err)? as u64;
        return Ok((Result1 { affected, ..Default::default() }, false));
    }
    let columns: Vec<String> = stmt.column_names().iter().map(|c| c.to_string()).collect();
    let mut rows = Vec::new();
    let mut cut = false;
    let mut q = stmt.query(values).map_err(err)?;
    while let Some(row) = q.next().map_err(err)? {
        if rows.len() >= max {
            cut = true;
            break;
        }
        rows.push((0..n).map(|i| row.get_ref(i).ok().and_then(text)).collect());
    }
    Ok((Result1 { columns, rows, affected: 0 }, cut))
}

impl FileSession for BuiltInSession {
    fn query(&mut self, sql: &str, max: usize) -> Result<Vec<(Result1, bool)>, String> {
        let mut out = Vec::new();
        let mut batch = rusqlite::Batch::new(&self.0, sql);
        while let Some(mut stmt) = batch.next().map_err(err)? {
            out.push(run(&mut stmt, &[], max)?);
        }
        Ok(out)
    }

    fn execute(&mut self, sql: &str, params: &[Option<&str>], max: usize) -> Result<(Result1, bool), String> {
        let mut stmt = self.0.prepare(sql).map_err(err)?;
        run(&mut stmt, params, max)
    }

    fn query_each(&mut self, sql: &str, max: usize) -> (Vec<(Result1, bool)>, Option<String>) {
        let mut out = Vec::new();
        let mut batch = rusqlite::Batch::new(&self.0, sql);
        loop {
            match batch.next() {
                Ok(Some(mut stmt)) => match run(&mut stmt, &[], max) {
                    Ok(r) => out.push(r),
                    Err(e) => return (out, Some(e)),
                },
                Ok(None) => return (out, None),
                Err(e) => return (out, Some(err(e))),
            }
        }
    }
}

/// The file opened by the engine in use.
pub(crate) fn open(path: &str, password: &str) -> Result<Box<dyn FileSession>, String> {
    engine().open(path, password)
}

/// The engine's version, the file opened (and made, when it is new) to be sure.
pub fn version(path: &str, password: &str) -> Result<String, String> {
    engine().version(path, password)
}

/// Every statement of `sql`, in order, and each one's result.
pub fn query(path: &str, password: &str, sql: &str, max: usize) -> Result<Vec<(Result1, bool)>, String> {
    open(path, password)?.query(sql, max)
}

/// The plan the file's engine chose for `sql`.
pub fn plan(path: &str, password: &str, sql: &str) -> Result<Vec<(usize, String)>, String> {
    open(path, password)?.plan(sql)
}

/// As [`query`], what ran before an error kept with it.
pub fn query_each(path: &str, password: &str, sql: &str, max: usize) -> (Vec<(Result1, bool)>, Option<String>) {
    match open(path, password) {
        Ok(mut s) => s.query_each(sql, max),
        Err(e) => (Vec::new(), Some(e)),
    }
}

/// One statement with `?` marks and `params` in their places.
pub fn execute(path: &str, password: &str, sql: &str, params: &[Option<&str>], max: usize) -> Result<(Result1, bool), String> {
    open(path, password)?.execute(sql, params, max)
}
