//! Firebird's wire protocol (Firebird 3 and later), from its documentation: to be written.

use crate::wire::Result1;
use crate::Column;
pub use crate::pg::Login;

const NOT_YET: &str = "Firebird is not written yet";

/// One connection to the server, open until dropped.
pub struct Conn {
    /// The server's version, as it says it.
    pub server_version: String,
}

impl Conn {
    /// Connects and logs in. `l.database`: the database's file path or alias on the server.
    pub fn connect(_l: &Login) -> Result<Conn, String> {
        Err(NOT_YET.into())
    }

    /// Runs `text` (SQL, one statement or several split on `;`); every result in order, each with whether rows past `max` were cut.
    pub fn query(&mut self, _text: &str, _max: usize) -> Result<Vec<(Result1, bool)>, String> {
        Err(NOT_YET.into())
    }

    /// One statement with value marks (`?`), `params` kept apart from it (`None` is NULL).
    pub fn execute(&mut self, _text: &str, _params: &[Option<&str>], _max: usize) -> Result<(Result1, bool), String> {
        Err(NOT_YET.into())
    }

    /// The databases the user may see, the server's own left out.
    pub fn databases(&mut self) -> Result<Vec<String>, String> {
        Err(NOT_YET.into())
    }

    /// The tables and views (RDB$RELATIONS, the system's left out): name, and whether it is a view.
    pub fn tables(&mut self, _database: &str) -> Result<Vec<(String, bool)>, String> {
        Err(NOT_YET.into())
    }

    /// A table's columns (RDB$RELATION_FIELDS), `PRI` for the primary key's.
    pub fn columns(&mut self, _database: &str, _table: &str) -> Result<Vec<Column>, String> {
        Err(NOT_YET.into())
    }

    /// The first `n` rows of a table, and whether there were more.
    pub fn rows(&mut self, _database: &str, _table: &str, _n: usize) -> Result<(Result1, bool), String> {
        Err(NOT_YET.into())
    }

    /// The plan the server chose for `text` (not run): a step a line, with its depth.
    pub fn plan(&mut self, _text: &str) -> Result<Vec<(usize, String)>, String> {
        Err(NOT_YET.into())
    }

    /// Starts a transaction on this connection (the protocol's own transaction).
    pub fn begin(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    pub fn commit(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    pub fn rollback(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }
}
