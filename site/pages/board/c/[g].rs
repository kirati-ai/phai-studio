//! /board/c/GROUP: a group's topics, 30 a page (?p=), and the form for a new one there.
use crate::phs_site::prelude::*;

pub struct Page {
    /// The window's title.
    pub heading: String,
    pub g: Group,
    pub list: Vec<Topic>,
    pub page: i64,
    pub more: bool,
    pub can_write: bool,
    pub write: Write,
}

pub fn load(req: &Request, db: &Db) -> Result<Page> {
    let g = group(req, req.param("g")).ok_or_else(not_found)?;
    let page = req.query("p").and_then(|p| p.parse::<i64>().ok()).unwrap_or(1).clamp(1, 1_000_000);
    let mut list = db.in_group(g.key, 31, (page - 1) * 30)?;
    let more = list.len() > 30;
    list.truncate(30);
    let can_write = !g.admin || admin(req).is_some();
    let write = write_part(req, l(req).new, true, g.key);
    Ok(Page { heading: format!("{} - {}", g.name, l(req).title), g, list, page, more, can_write, write })
}

pub fn post_new(req: &Request, db: &Db, f: Post) -> Result<Reply> {
    let back = format!("/board/c/{}", group(req, req.param("g")).ok_or_else(not_found)?.key);
    post_topic(req, db, f, &back)
}
