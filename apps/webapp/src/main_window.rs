//! MainWindow: the web app's window. Phai Studio made this file once; it is ours.
//! The window itself is in main_window_ui.rs, which Phai Studio writes from main_window.phf.

use crate::main_window_ui::{MainWindowEvents, MainWindowUi};

/// What the window opens: the app's address, its name and its icon.
#[derive(Default)]
pub struct MainWindow {
    pub url: String,
    pub title: Option<String>,
    pub icon: Option<String>,
}

impl MainWindow {
    /// `URL [--title T] [--icon FILE]`.
    pub fn from_args(args: impl Iterator<Item = String>) -> MainWindow {
        let mut w = MainWindow::default();
        let mut it = args.peekable();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--title" => w.title = it.next(),
                "--icon" => w.icon = it.next(),
                _ if w.url.is_empty() => w.url = a,
                _ => {}
            }
        }
        w
    }
}

impl MainWindowEvents for MainWindow {
    fn loaded(&mut self, ui: &MainWindowUi) {
        if let Some(t) = &self.title {
            ui.set_title(t);
        }
        if let Some(ico) = self.icon.as_ref().and_then(|i| std::fs::read(i).ok()) {
            phai_ui::form::set_icon(ui.hwnd, &ico);
        }
        ui.page.navigate(&self.url);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn its_address_title_and_icon_come_from_its_arguments() {
        let w = super::MainWindow::from_args(["http://localhost:8790/", "--title", "ร้านค้า", "--icon", "shop.ico"].map(String::from).into_iter());
        assert_eq!((w.url.as_str(), w.title.as_deref(), w.icon.as_deref()), ("http://localhost:8790/", Some("ร้านค้า"), Some("shop.ico")));
    }
}
