//! /board: the groups with how many topics each has, the latest topics, and the form for a new one.
use crate::phs_site::prelude::*;

pub struct Page {
    pub counts: Vec<(String, i64)>,
    pub latest: Vec<Topic>,
    pub write: Write,
}

pub fn load(req: &Request, db: &Db) -> Result<Page> {
    Ok(Page { counts: db.group_counts()?, latest: db.latest(15)?, write: write_part(req, l(req).new, true, "start") })
}

/// How many topics a group has.
pub fn count_of(counts: &[(String, i64)], key: &str) -> i64 {
    counts.iter().find(|(k, _)| k == key).map(|(_, n)| *n).unwrap_or(0)
}

pub fn post_new(req: &Request, db: &Db, f: Post) -> Result<Reply> {
    post_topic(req, db, f, "/board")
}
