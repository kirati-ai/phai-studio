//! /demo/shop: the example web app runs Rust as WebAssembly, which the page's policy must allow
//! ('wasm-unsafe-eval'); the rest is phs's own policy as it stands.
use crate::phs_site::prelude::*;

pub struct Page {}

pub fn load(req: &Request, _db: &Db) -> Result<Page> {
    let n = req.nonce();
    req.set_header(
        "Content-Security-Policy",
        &format!(
            "default-src 'self'; script-src 'self' 'nonce-{n}' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; \
             font-src 'self' data:; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'self'"
        ),
    );
    Ok(Page {})
}
