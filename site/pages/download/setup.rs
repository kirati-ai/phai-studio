//! GET /download/setup: the Windows installer, from GitHub Releases, counted. Every download
//! counts, robots too (the owner's wish); a HEAD only checks the link, so it does not.
use crate::phs_site::prelude::*;

pub fn get(req: &Request, _db: &Db) -> Result<Reply> {
    if req.method() == "GET" {
        count(1, 0);
    }
    Ok(Reply::status(302).with("Location", &release().setup_url()).with("Cache-Control", "no-store"))
}
