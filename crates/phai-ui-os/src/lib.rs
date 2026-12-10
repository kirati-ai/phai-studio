//! Phai forms on Linux. The same `.phf` and the same program code as on Windows: Phai Studio
//! writes `src/os/<form>_ui.rs` from each form, a project names this crate `phai_ui` when it
//! builds for Linux (`extern crate phai_ui_os as phai_ui;`), and the program's
//! `phai_ui::ctl::TextBox`, `phai_ui::text::tf`... are these: the form is laid out and drawn by
//! phai-surface, in its window by phai-app (Phai Desktop's Wayland; on Windows a window of its own,
//! so a program is tried here before it goes to Linux).
//!
//! The way phai-web takes the same program to a web page (docs/linux-plan.md): the same names,
//! the same `form::` calls in the code Studio writes, its `events.rs`, and phai-ui's `text.rs`
//! and `convert.rs` themselves. Step ล1: the window, labels, buttons, text boxes, check boxes,
//! round choices, lists, combos, panels, progress, pictures, a status bar, message boxes and timers.

pub mod app;
#[path = "../../phai-ui/src/convert.rs"]
pub mod convert;
pub mod ctl;
pub mod device;
#[path = "../../phai-web/src/events.rs"]
pub mod events;
pub mod form;
mod host;
pub use host::Os;
pub mod prelude;
#[path = "../../phai-ui/src/text.rs"]
pub mod text;
pub mod win;
