//! MongoDB's wire protocol (OP_MSG) and BSON, from their specifications: to be written.

use crate::wire::Result1;
use crate::Column;
pub use crate::pg::Login;

const NOT_YET: &str = "MongoDB is not written yet";

/// One connection to the server, open until dropped.
pub struct Conn {
    /// The server's version, as it says it.
    pub server_version: String,
}

impl Conn {
    /// Connects and logs in. `l.database`: the database to start in (`admin` when empty).
    pub fn connect(_l: &Login) -> Result<Conn, String> {
        Err(NOT_YET.into())
    }

    /// Runs `text` (mongosh's words: db.<collection>.find({...}), insertOne, updateMany, deleteMany, aggregate, countDocuments, or a command document {...}); every result in order, each with whether rows past `max` were cut.
    pub fn query(&mut self, _text: &str, _max: usize) -> Result<Vec<(Result1, bool)>, String> {
        Err(NOT_YET.into())
    }

    /// One statement with value marks (none), `params` kept apart from it (`None` is NULL).
    pub fn execute(&mut self, _text: &str, _params: &[Option<&str>], _max: usize) -> Result<(Result1, bool), String> {
        Err(NOT_YET.into())
    }

    /// The databases the user may see, the server's own left out.
    pub fn databases(&mut self) -> Result<Vec<String>, String> {
        Err(NOT_YET.into())
    }

    /// The collections and views of a database: name, and whether it is a view.
    pub fn tables(&mut self, _database: &str) -> Result<Vec<(String, bool)>, String> {
        Err(NOT_YET.into())
    }

    /// A collection's fields, as a sample of its documents has them; `_id` is `PRI`.
    pub fn columns(&mut self, _database: &str, _table: &str) -> Result<Vec<Column>, String> {
        Err(NOT_YET.into())
    }

    /// The first `n` documents of a collection, a field a column, and whether there were more.
    pub fn rows(&mut self, _database: &str, _table: &str, _n: usize) -> Result<(Result1, bool), String> {
        Err(NOT_YET.into())
    }

    /// The plan the server chose for `text` (not run): a step a line, with its depth.
    pub fn plan(&mut self, _text: &str) -> Result<Vec<(usize, String)>, String> {
        Err(NOT_YET.into())
    }

    /// Starts a transaction on this connection (a session's transaction where the server has one).
    pub fn begin(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    pub fn commit(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    pub fn rollback(&mut self) -> Result<(), String> {
        Err(NOT_YET.into())
    }

    /// Changes one value: `column` of the document found by `keys` (its key columns and values).
    pub fn update_cell(&mut self, _database: &str, _table: &str, _column: &str, _value: Option<&str>, _keys: &[(String, String)]) -> Result<u64, String> {
        Err(NOT_YET.into())
    }

    /// Deletes the document found by `keys`.
    pub fn delete_row(&mut self, _database: &str, _table: &str, _keys: &[(String, String)]) -> Result<u64, String> {
        Err(NOT_YET.into())
    }

    /// Adds a document: these columns, these values.
    pub fn insert_row(&mut self, _database: &str, _table: &str, _values: &[(String, Option<String>)]) -> Result<u64, String> {
        Err(NOT_YET.into())
    }
}
