//! GET /download/setup (Windows), /download/linux-x86_64, /download/linux-aarch64: the release's
//! file on GitHub, counted (`site::download_reply`).
use crate::phs_site::prelude::*;

pub fn get(req: &Request, _db: &Db) -> Result<Reply> {
    download_reply(req, req.param("file")).ok_or_else(not_found)
}
