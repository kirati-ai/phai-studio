//! What every page of this site sees: PHP's values and functions (phs::php), and the site's own
//! code its PHP had (app, written by phs convert).

pub use phs::php::prelude::*;

#[path = "app.rs"]
pub mod app;

#[path = "code/mod.rs"]
pub mod code;
