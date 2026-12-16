//! Every path of phai-studio.monrak.net: its PHP's front controller (public/index.php) runs here as PHP's web server
//! ran it (phs::php::sapi). Written by phs convert: convert again, or take it as yours (CONVERT.md).
use crate::phs_site::prelude::*;

/// The PHP checks its own CSRF token (its forms carry the PHP's, not phs's).
pub const CSRF: bool = false;

fn front(req: &Request) -> Result<Reply> {
    phs_db::pdo::ready();
    code::ready();
    let root = phs::php::rt::site_path("public").string();
    Ok(phs::php::sapi::serve(&req.incoming("/index.php", &root), "public/index.php").into())
}

pub fn get(req: &Request, _db: &Db) -> Result<Reply> {
    front(req)
}

pub fn post(req: &Request, _db: &Db) -> Result<Reply> {
    front(req)
}

pub fn put(req: &Request, _db: &Db) -> Result<Reply> {
    front(req)
}

pub fn patch(req: &Request, _db: &Db) -> Result<Reply> {
    front(req)
}

pub fn delete(req: &Request, _db: &Db) -> Result<Reply> {
    front(req)
}
