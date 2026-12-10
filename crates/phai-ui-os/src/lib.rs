//! phai-ui-os moved into phai-ui as `phai_ui::os` (2026-12-10, docs/phai-ui-merge.md; the owner: "ฉันอยากให้ phai-ui
//! รองรับทั้ง windows และ linux"). On Linux phai-ui's own names are these, so a program names `phai_ui` with the
//! feature `drawn` and needs no `extern crate phai_ui_os as phai_ui`. Passed on from there for one release.

pub use phai_ui::os::*;
pub use phai_ui::drawn;
