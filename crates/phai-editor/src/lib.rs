//! **phai-editor** - Phai's code editor: Monaco's design (a piece table, cursors, edit commands)
//! in Rust, drawn with Win32 so Thai shapes as everywhere else on Windows, and by phai-surface on
//! Linux's drawn forms (the same core: state.rs).

pub mod buffer;
pub mod crumbs;
pub mod model;
pub(crate) mod state;
pub mod syntax;
pub mod tools;
/// The editor as a window of its own (Win32).
#[cfg(windows)]
pub mod view;
/// The editor as a control on a form Phai draws (phai-surface): on Linux it is `view`, with the same
/// calls; on Windows with the `drawn` feature it is here too (a drawn window, and its tests).
#[cfg(any(not(windows), feature = "drawn"))]
#[path = "view_os.rs"]
pub mod drawn;
#[cfg(not(windows))]
pub use drawn as view;
pub mod lsp;
pub mod popup;
pub mod prefs;
