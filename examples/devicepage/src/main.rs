//! ข้อมูลเครื่อง · Device info: one page that shows every value of `phai_ui::device` - the same
//! program on Windows, Phai OS and the web (a PWA) - to read them on real phones, tablets and
//! computers and write down what each one gives (phai-studio docs/web.md "ข้อมูลเครื่อง").
//! `main_window.phf` is the window's design, `main_window_ui.rs` what Phai Studio writes from it,
//! and `main_window.rs` what its controls do.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_arch = "wasm32")]
extern crate phai_web as phai_ui;

mod main_window;
#[cfg_attr(target_arch = "wasm32", path = "web/main_window_ui.rs")]
mod main_window_ui;
mod text;

fn main() {
    text::load();
    main_window_ui::MainWindowUi::run(main_window::MainWindow::default());
}
