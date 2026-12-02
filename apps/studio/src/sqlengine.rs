//! phai-sql as phai-data's file engine in Phai Studio: every database file a connection names
//! (`Kind::Sqlite` - Server Explorer's, a form's table) is opened by phai-sql, Phai's own engine,
//! not by the SQLite library phai-data has built in. A file with a password is opened encrypted
//! as SQLCipher 4 does; one with key slots beside it (`<file>-keys`) with any one person's
//! password, or - none given - with the Windows user signed in when a slot is theirs.
//!
//! The same adapter as Phai Database Studio's (its src/engine.rs), without its Options.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use phai_data::sqlite::{FileEngine, FileSession};
use phai_data::wire::Result1;
use phai_sql::{Database, Key, KeySlots, Value};

struct PhaiSql;

/// Files go to phai-sql from now on.
pub fn install() {
    phai_data::sqlite::set_file_engine(PhaiSql);
}

/// The file keys key slots gave this run, by file and the password that unlocked it: unlocking
/// is slow on purpose (Argon2id), so it is done once, and kept in memory only.
static UNLOCKED: Mutex<Option<HashMap<(String, String), Key>>> = Mutex::new(None);

/// The key that opens `path` with `password`: a key slot's file key when the file has slots,
/// else the password itself; `None` for a file without either.
fn key_for(path: &str, password: &str) -> Result<Option<Key>, String> {
    if !KeySlots::path_for(Path::new(path)).is_file() {
        return Ok((!password.is_empty()).then(|| Key::Password(password.into())));
    }
    let id = (path.to_string(), password.to_string());
    if let Some(k) = UNLOCKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(&id) {
        return Ok(Some(k.clone()));
    }
    let slots = KeySlots::load(Path::new(path)).map_err(|e| e.to_string())?;
    let key = if password.is_empty() { slots.unlock_windows_user() } else { slots.unlock_password(password) }.map_err(|e| e.to_string())?;
    UNLOCKED.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(id, key.clone());
    Ok(Some(key))
}

fn open(path: &str, password: &str) -> Result<Database, String> {
    let exists = Path::new(path).exists();
    let db = match (key_for(path, password)?, exists) {
        (None, true) => Database::open_writable(path),
        (None, false) => Database::create(path),
        (Some(k), true) => Database::open_writable_encrypted(path, &k),
        (Some(k), false) => Database::create_encrypted(path, &k),
    };
    db.map_err(|e| e.to_string())
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::Integer(i) => Some(i.to_string()),
        Value::Real(f) => Some(phai_sql::real_to_text(*f)),
        Value::Text(s) => Some(s.clone()),
        Value::Blob(b) => Some(format!("0x{}", b.iter().map(|x| format!("{x:02X}")).collect::<String>())),
    }
}

/// Whether a statement gives rows: a query, a pragma, a change with RETURNING.
fn gives_rows(sql: &str) -> bool {
    let first = sql.trim_start().split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or("").to_ascii_uppercase();
    matches!(first.as_str(), "SELECT" | "WITH" | "VALUES" | "PRAGMA" | "EXPLAIN") || sql.to_ascii_uppercase().contains("RETURNING")
}

struct Session(Database);

impl Session {
    fn run(&mut self, sql: &str, params: &[Value], max: usize) -> Result<(Result1, bool), String> {
        if !gives_rows(sql) {
            let affected = self.0.execute(sql, params).map_err(|e| e.to_string())? as u64;
            return Ok((Result1 { affected, ..Default::default() }, false));
        }
        let mut rows = Vec::new();
        let mut cut = false;
        let columns = self
            .0
            .query_each(sql, params, &mut |row| {
                if rows.len() >= max {
                    cut = true;
                    return false;
                }
                rows.push(row.iter().map(text).collect());
                true
            })
            .map_err(|e| e.to_string())?;
        Ok((Result1 { columns, rows, affected: 0 }, cut))
    }
}

impl FileSession for Session {
    fn query(&mut self, sql: &str, max: usize) -> Result<Vec<(Result1, bool)>, String> {
        let statements: Vec<String> = phai_sql::split_statements(sql).map_err(|e| e.to_string())?.into_iter().map(str::to_string).collect();
        statements.iter().map(|s| self.run(s, &[], max)).collect()
    }

    /// The plan phai-sql chose for a SELECT, in SQLite's EXPLAIN QUERY PLAN words.
    fn plan(&mut self, sql: &str) -> Result<Vec<(usize, String)>, String> {
        Ok(self.0.query_plan(sql).map_err(|e| e.to_string())?.into_iter().map(|s| (s.depth, s.detail)).collect())
    }

    /// Statement by statement: what ran before one that failed is kept, with its error.
    fn query_each(&mut self, sql: &str, max: usize) -> (Vec<(Result1, bool)>, Option<String>) {
        let statements: Vec<String> = match phai_sql::split_statements(sql) {
            Ok(v) => v.into_iter().map(str::to_string).collect(),
            Err(e) => return (Vec::new(), Some(e.to_string())),
        };
        let mut out = Vec::new();
        for s in &statements {
            match self.run(s, &[], max) {
                Ok(r) => out.push(r),
                Err(e) => return (out, Some(e)),
            }
        }
        (out, None)
    }

    fn execute(&mut self, sql: &str, params: &[Option<&str>], max: usize) -> Result<(Result1, bool), String> {
        let values: Vec<Value> = params.iter().map(|p| p.map(|s| Value::Text(s.to_string())).unwrap_or(Value::Null)).collect();
        self.run(sql, &values, max)
    }
}

impl FileEngine for PhaiSql {
    fn version(&self, path: &str, password: &str) -> Result<String, String> {
        let db = open(path, password)?;
        let n = db.tables().iter().filter(|t| !t.name.starts_with("sqlite_")).count();
        Ok(format!("phai-sql, {n} table(s)"))
    }

    fn open(&self, path: &str, password: &str) -> Result<Box<dyn FileSession>, String> {
        Ok(Box::new(Session(open(path, password)?)))
    }
}

#[cfg(test)]
mod tests {
    /// A database file made, filled, read and changed through phai-data - Server Explorer's way
    /// to it - with phai-sql underneath; and one with a password, which the SQLite library
    /// built in could not open.
    #[test]
    fn server_explorers_files_are_phai_sqls() {
        super::install();
        let dir = std::env::temp_dir().join(format!("phai-studio-sql-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, password) in [("plain.phdb", ""), ("locked.phdb", "ไผ่ 2026")] {
            let c = phai_data::Connection { kind: phai_data::Kind::Sqlite, host: dir.join(name).to_string_lossy().to_string(), password: password.into(), ..Default::default() };
            assert!(c.test().unwrap().starts_with("phai-sql"), "{:?}", c.test());
            c.execute(None, "CREATE TABLE fruit (id INTEGER PRIMARY KEY, name TEXT, kg REAL)", &[]).unwrap();
            c.execute(None, "INSERT INTO fruit (name, kg) VALUES (?, 2.5), ('ทุเรียน', 1)", &[Some("มะม่วง".into())]).unwrap();
            let tables = c.tables("main").unwrap();
            assert!(tables.iter().any(|(t, _)| t == "fruit"), "{tables:?}");
            let r = c.query(None, "SELECT name, kg FROM fruit ORDER BY id").unwrap();
            assert_eq!(r.rows, vec![vec!["มะม่วง".to_string(), "2.5".to_string()], vec!["ทุเรียน".to_string(), "1.0".to_string()]]);
        }
        // The locked one is no SQLite file without its password.
        let head = std::fs::read(dir.join("locked.phdb")).unwrap();
        assert!(!head.starts_with(b"SQLite format 3"), "encrypted on the disk");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
