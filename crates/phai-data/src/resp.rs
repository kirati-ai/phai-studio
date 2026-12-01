//! Redis's protocol (RESP2 / RESP3), from its specification: to be written. Valkey, Garnet and
//! other servers that speak it are reached the same way.

use crate::wire::Result1;
use crate::Column;
pub use crate::pg::Login;

const NOT_YET: &str = "Redis is not written yet";

/// One connection to the server, open until dropped.
pub struct Conn {
    /// The server's version, as it says it.
    pub server_version: String,
}

impl Conn {
    /// Connects and logs in. `l.database`: the database's number (`0` when empty).
    pub fn connect(_l: &Login) -> Result<Conn, String> {
        Err(NOT_YET.into())
    }

    /// Runs `text` (commands, a line each, as redis-cli takes them); every result in order, each with whether rows past `max` were cut.
    pub fn query(&mut self, _text: &str, _max: usize) -> Result<Vec<(Result1, bool)>, String> {
        Err(NOT_YET.into())
    }

    /// One statement with value marks (none: Redis has no statements with values), `params` kept apart from it (`None` is NULL).
    pub fn execute(&mut self, _text: &str, _params: &[Option<&str>], _max: usize) -> Result<(Result1, bool), String> {
        Err(NOT_YET.into())
    }

    /// The databases the user may see, the server's own left out.
    pub fn databases(&mut self) -> Result<Vec<String>, String> {
        Err(NOT_YET.into())
    }

    /// The keys of a database (SCAN, at most 1000): name, and whether it is a view.
    pub fn tables(&mut self, _database: &str) -> Result<Vec<(String, bool)>, String> {
        Err(NOT_YET.into())
    }

    /// A key's columns by its type: string `value`; hash `field`, `value`; list `index`, `value`; set `member`; zset `member`, `score`; stream `id`, `fields`.
    pub fn columns(&mut self, _database: &str, _table: &str) -> Result<Vec<Column>, String> {
        Err(NOT_YET.into())
    }

    /// The first `n` items of a key, and whether there were more.
    pub fn rows(&mut self, _database: &str, _table: &str, _n: usize) -> Result<(Result1, bool), String> {
        Err(NOT_YET.into())
    }

    /// The plan the server chose for `text` (not run): a step a line, with its depth.
    pub fn plan(&mut self, _text: &str) -> Result<Vec<(usize, String)>, String> {
        Err(NOT_YET.into())
    }

    /// Starts a transaction on this connection (MULTI ... EXEC).
    pub fn begin(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    pub fn commit(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    pub fn rollback(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    /// Changes one value: `column` of the item of a key found by `keys` (its key columns and values).
    pub fn update_cell(&mut self, _database: &str, _table: &str, _column: &str, _value: Option<&str>, _keys: &[(String, String)]) -> Result<u64, String> {
        Err(NOT_YET.into())
    }

    /// Deletes the item of a key found by `keys`.
    pub fn delete_row(&mut self, _database: &str, _table: &str, _keys: &[(String, String)]) -> Result<u64, String> {
        Err(NOT_YET.into())
    }

    /// Adds a item of a key: these columns, these values.
    pub fn insert_row(&mut self, _database: &str, _table: &str, _values: &[(String, Option<String>)]) -> Result<u64, String> {
        Err(NOT_YET.into())
    }
}
