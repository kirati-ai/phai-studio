//! The site's code, written as Rust by phs convert from its PHP (Phai Studio's docs/phs_blueprint.md พ4 ก4):
//! its classes, functions and constants, given to phs::php::rt once (`ready`).
#![allow(non_snake_case, unused_imports, clippy::all)]
use phs::php::prelude::*;
use phs::php::rt::{ClassInfo, Method};

pub mod public_board;
pub mod public_index;

/// The site's classes.
pub static CLASSES: &[ClassInfo] = &[
];

/// The site's functions, by their names (lowercase).
pub static FUNCTIONS: &[(&str, Method)] = &[
    ("board_groups", public_board::fn_board_groups),
    ("board_question", public_board::fn_board_question),
    ("board_db", public_board::fn_board_db),
    ("board_text", public_board::fn_board_text),
    ("board_ago", public_board::fn_board_ago),
    ("board_monrak", public_board::fn_board_monrak),
    ("board_page", public_board::fn_board_page),
    ("counts", public_index::fn_counts),
    ("is_bot", public_index::fn_is_bot),
    ("e", public_index::fn_e),
    ("v", public_index::fn_v_),
    ("gallery", public_index::fn_gallery),
];

/// The site's constants (`const X = ...` outside a class).
pub static CONSTS: &[(&str, fn() -> R)] = &[
];

/// The site's PHP files by their paths, each what runs when it is included (`require`).
pub static FILES: &[(&str, Method)] = &[
    ("public/board.php", public_board::__file),
    ("public/index.php", public_index::__file),
];

/// Gives the site's classes, functions, constants and files to phs::php (the first call; each later one is nothing).
pub fn ready() {
    rt::register(CLASSES, FUNCTIONS, CONSTS);
    phs::php::include::register_files(FILES);
}
