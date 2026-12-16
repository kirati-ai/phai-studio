// Written by phs from this site's pages/, parts/ and layouts/: do not edit (docs/phs.md 1).
#![allow(dead_code, unused_imports, unused_variables, non_snake_case, clippy::all)]

#[path = "site.rs"]
pub mod site;
pub type Db = ();

/// Which build of the site this is (phs build writes it from what the site is made of).
pub const BUILD: phs::Build = phs::Build { id: "36abe7822238", at: 1797432950 };

/// What every page and `.rs` of this site sees.
pub mod prelude {
    pub use phs::prelude::*;
    pub use super::Db;
    pub use super::site::*;
    pub use super::BUILD;
}

#[path = "../pages/[...path].rs"]
pub mod page_1_path;

pub static ROUTES: &[phs::Route] = &[
    phs::Route { segs: &[phs::Seg::Rest("path")], file: "pages/[...path].rs", open: true },
];

fn open_db() -> phs::Result<Db> {
    Ok(())
}

fn call(i: usize, req: &mut phs::Request, db: &Db, ans: &mut phs::Answer) -> phs::Result<()> {
    match i {
        0 => page_1(req, db, ans),
        _ => Err(phs::not_found()),
    }
}

fn page_1(req: &mut phs::Request, db: &Db, ans: &mut phs::Answer) -> phs::Result<()> {
    match req.method() {
        "GET" | "HEAD" => { let r = page_1_path::get(req, db)?; ans.reply(r) }
        "POST" => { let r = page_1_path::post(req, db)?; ans.reply(r) }
        "PUT" => { let r = page_1_path::put(req, db)?; ans.reply(r) }
        "PATCH" => { let r = page_1_path::patch(req, db)?; ans.reply(r) }
        "DELETE" => { let r = page_1_path::delete(req, db)?; ans.reply(r) }
        _ => ans.reply(phs::Reply::status(405).with("Allow", "GET, POST, PUT, PATCH, DELETE")),
    }
}

/// The site, for `phs::run(phs_site::SITE)`.
pub const SITE: phs::Site<Db> = phs::Site { name: "site-phs", routes: ROUTES, call, open_db };
