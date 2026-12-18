//! /board/admin: the board's back office. Signed out: the sign-in form (board.rs, `login`: the
//! people in board-admins, a wrong password waits longer each time). Signed in: the newest 100
//! topics and replies, each with its delete button, and the way out.
use crate::phs_site::prelude::*;

pub struct Page {
    /// The window's title.
    pub heading: String,
    pub who: Option<String>,
    pub topics: Vec<Topic>,
    pub replies: Vec<ReplyRow>,
}

pub fn load(req: &Request, db: &Db) -> Result<Page> {
    let who = admin(req);
    let (topics, replies) = if who.is_some() { (db.newest(100)?, db.newest_replies(100)?) } else { (Vec::new(), Vec::new()) };
    Ok(Page { heading: format!("{} - {}", l(req).admin, l(req).title), who, topics, replies })
}

pub fn post_login(req: &Request, _db: &Db, f: SignIn) -> Result<Reply> {
    Ok(login(req, f))
}

form! {
    pub struct Nothing {}
}

pub fn post_logout(req: &Request, _db: &Db, _f: Nothing) -> Result<Reply> {
    Ok(logout(req))
}

pub fn post_delete(req: &Request, db: &Db, f: Delete) -> Result<Reply> {
    delete(req, db, f)
}
