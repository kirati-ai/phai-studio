//! /board/t/ID: a topic, its replies, and the form to answer it; the back office sees a delete
//! button on each. Each person's visit counts as one more read (robots do not).
use crate::phs_site::prelude::*;

pub struct Page {
    /// The window's title.
    pub heading: String,
    pub t: Topic,
    pub g: Group,
    pub replies: Vec<ReplyRow>,
    pub admin: bool,
    pub write: Write,
}

pub fn load(req: &Request, db: &Db) -> Result<Page> {
    let id: i64 = req.param("id").parse().map_err(|_| not_found())?;
    let mut t = db.topic(id)?.ok_or_else(not_found)?;
    if !is_bot(req) {
        db.seen(id)?;
        t.views += 1;
    }
    let g = group(req, &t.grp).unwrap_or(Group { key: "", icon: "ti-folder", name: "", about: "", admin: false });
    let replies = db.replies_of(id)?;
    let write = write_part(req, l(req).reply, false, "");
    Ok(Page { heading: format!("{} - {}", t.title, l(req).title), t, g, replies, admin: admin(req).is_some(), write })
}

pub fn post_reply(req: &Request, db: &Db, f: Post) -> Result<Reply> {
    let id: i64 = req.param("id").parse().map_err(|_| not_found())?;
    post_reply_to(req, db, f, id)
}
