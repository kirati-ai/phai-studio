//! phai-webapp: a web app in a window of its own, without the person's browser (phai-browser's
//! request 3, Phai Studio's plan ว6). Its window is `main_window.phf` (a browser control filling it),
//! the page drawn by Phai Web Runtime (docs/webview.md). Phai Studio's Build > Run as App starts it.
//!
//!   phai-webapp URL [--title "ชื่อ"] [--icon app.ico]

#![windows_subsystem = "windows"]

mod main_window;
mod main_window_ui;

fn main() {
    main_window_ui::MainWindowUi::run(main_window::MainWindow::from_args(std::env::args().skip(1)));
}
