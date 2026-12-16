//! Add Connection in one window: the kinds of database as cards along the top - MySQL / MariaDB,
//! PostgreSQL, a SQLite file - and below, what the chosen one needs, changing as another card is
//! chosen, as tabs do. Test connection says whether it answers before OK keeps it.
//!
//! The window is add_connection.phf (add_connection_ui.rs on Windows, os/add_connection_ui.rs on Linux,
//! both written by Studio). A card is a panel of class `card` with a Click, its badge and words Clicks of
//! the same card; the chosen one is given the class `card primary`, so its frame is the theme's.
//!
//! What if: a card chosen again (nothing changes, what Test said stays); a port and a user as some database
//! has them by default follow the card, ones typed stay (compared with every server's defaults: the card
//! before may be SQLite, which has neither); OK with no server or file named (said, the window stays); Test
//! while nothing answers (what to check, in words: [`said_of`]); `PHAI_CONNECT_KIND=N` (a card chosen as it
//! opens), `PHAI_CONNECT_CLICK=N,M,..` (cards clicked in turn, as the mouse would), `PHAI_CONNECT_TEST`
//! (Test pressed) and `PHAI_ASK_SHOT=FILE.png` (Windows: photographed, then closed): checked by picture.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::add_connection_ui::{AddConnectionEvents, AddConnectionUi};
use phai_data::{Connection, Kind};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};
use std::path::Path;

/// The kinds, in the cards' order.
pub const KINDS: [Kind; 3] = [Kind::MySql, Kind::Postgres, Kind::Sqlite];

#[derive(Default)]
pub struct AddConnection {
    /// The connection being changed, when one is: its boxes filled from it, its card chosen.
    start: Option<Connection>,
    /// The card chosen (none until the window opens).
    kind: Option<usize>,
    /// What OK answered: the connection the boxes say; None: cancelled.
    pub chosen: Option<Connection>,
}

/// Shows the window over `owner`, on `start` when a connection is being changed; the connection
/// chosen, or `None` on Cancel. (Kept by the caller once it answers.)
#[cfg(windows)]
pub fn choose(owner: windows::Win32::Foundation::HWND, start: Option<&Connection>) -> Option<Connection> {
    let (_, w) = AddConnectionUi::show_dialog_for(owner, AddConnection::changing(start.cloned()));
    w.and_then(|w| w.chosen)
}

/// What a failed connection means, in words a person can act on: nothing answering at the
/// address (os error 10061) is the server not running there, or another port.
pub fn said_of(c: &Connection, e: &str) -> String {
    if e.contains("10061") || e.contains("actively refused") || e.contains("Connection refused") {
        return tf("Nothing answers at {0}:{1} - is {2} running there, on that port?", &[&c.host, &c.port, &c.kind.name()]);
    }
    if e.contains("11001") || e.contains("No such host") {
        return tf("No computer is named {0} - check the Server box.", &[&c.host]);
    }
    e.to_string()
}

/// The port and user a server's card gives, from what the boxes have (`port`, `user`) as card `was` left
/// them: what some database has by default (or nothing) follows the card; what was typed stays.
pub fn defaults_for(kind: Kind, port: &str, user: &str) -> (Option<String>, Option<&'static str>) {
    let ports = [Kind::MySql.default_port().to_string(), Kind::Postgres.default_port().to_string()];
    let port = (port.trim().is_empty() || ports.iter().any(|p| p == port.trim())).then(|| kind.default_port().to_string());
    let user = (user.trim().is_empty() || ["root", "postgres"].contains(&user.trim())).then_some(if kind == Kind::Postgres { "postgres" } else { "root" });
    (port, user)
}

impl AddConnection {
    /// For a connection being changed (None: a new one).
    pub fn changing(start: Option<Connection>) -> AddConnection {
        AddConnection { start, ..AddConnection::default() }
    }

    /// The cards, by kind: the panel and its words, for clicks as the mouse sends them.
    fn card(ui: &AddConnectionUi, k: usize) -> phai_ui::ctl::Panel {
        [ui.card_mysql, ui.card_postgres, ui.card_sqlite][k]
    }

    /// The connection as the boxes say.
    fn read(&self, ui: &AddConnectionUi) -> Connection {
        let kind = KINDS[self.kind.unwrap_or(0)];
        if kind == Kind::Sqlite {
            return Connection { host: ui.file.text().trim().trim_matches('"').to_string(), kind, ..Default::default() };
        }
        Connection {
            host: ui.host.text().trim().into(),
            port: ui.port.text().trim().parse().unwrap_or(kind.default_port()),
            user: ui.user.text().trim().into(),
            password: ui.password.text(),
            database: ui.database.text().trim().into(),
            ssl: ui.ssl.checked(),
            trust_cert: ui.trust.checked(),
            kind,
            ..Default::default()
        }
    }

    /// Card `k` chosen: framed as the theme frames a card chosen, its fields shown, a server's user and
    /// port as its kind usually has them unless they were changed.
    fn set_kind(&mut self, ui: &AddConnectionUi, k: usize) {
        let k = k.min(KINDS.len() - 1);
        let was = self.kind.replace(k);
        if was == Some(k) {
            return;
        }
        for i in 0..KINDS.len() {
            Self::card(ui, i).set_class(if i == k { "card primary" } else { "card" });
        }
        let file = KINDS[k] == Kind::Sqlite;
        for c in [ui.server_label, ui.port_label, ui.user_label, ui.password_label, ui.database_label] {
            c.set_visible(!file);
        }
        for c in [ui.host, ui.port, ui.user, ui.password, ui.database] {
            c.set_visible(!file);
        }
        ui.ssl.set_visible(!file);
        ui.trust.set_visible(!file);
        ui.file_label.set_visible(file);
        ui.file.set_visible(file);
        ui.browse.set_visible(file);
        ui.file_note.set_visible(file);
        if !file {
            let (port, user) = defaults_for(KINDS[k], &ui.port.text(), &ui.user.text());
            if let Some(p) = port {
                ui.port.set_text(&p);
            }
            if let Some(u) = user {
                ui.user.set_text(u);
            }
        }
        ui.say.set_text("");
    }

    /// For checking: a click in the middle of card `k`, as the mouse sends it (Windows: to the card's panel).
    fn click_card(&mut self, ui: &AddConnectionUi, k: usize) {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::{LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging as wm;
            let h = Self::card(ui, k.min(KINDS.len() - 1)).hwnd();
            let (w, ht) = Self::card(ui, k.min(KINDS.len() - 1)).client_size();
            let at = LPARAM((((ht / 2) << 16) | (w / 2)) as isize);
            unsafe {
                wm::SendMessageW(h, wm::WM_LBUTTONDOWN, Some(WPARAM(1)), Some(at));
                wm::SendMessageW(h, wm::WM_LBUTTONUP, Some(WPARAM(0)), Some(at));
            }
        }
        #[cfg(not(windows))]
        self.set_kind(ui, k);
    }
}

impl AddConnectionEvents for AddConnection {
    fn loaded(&mut self, ui: &AddConnectionUi) {
        let c = self.start.clone().unwrap_or_default();
        if self.start.is_some() {
            ui.set_title(t("Change Connection"));
        }
        ui.host.set_text(if c.host.is_empty() || c.kind == Kind::Sqlite { "localhost" } else { &c.host });
        ui.port.set_text(&if c.port == 0 { String::new() } else { c.port.to_string() });
        ui.user.set_text(&c.user);
        ui.password.set_text(&c.password);
        ui.database.set_text(&c.database);
        ui.ssl.set_checked(c.ssl);
        ui.trust.set_checked(c.trust_cert);
        ui.file.set_text(if c.kind == Kind::Sqlite { &c.host } else { "" });
        let kind = KINDS.iter().position(|k| *k == c.kind).filter(|_| self.start.is_some()).unwrap_or(0);
        let kind = std::env::var("PHAI_CONNECT_KIND").ok().and_then(|v| v.parse().ok()).unwrap_or(kind);
        self.set_kind(ui, kind);
    }

    fn shown(&mut self, ui: &AddConnectionUi) {
        // `PHAI_CONNECT_CLICK=N,M,..`: those cards clicked in turn, as the mouse would.
        for c in std::env::var("PHAI_CONNECT_CLICK").unwrap_or_default().split(',').filter_map(|v| v.trim().parse::<usize>().ok()) {
            self.click_card(ui, c);
        }
        // `PHAI_CONNECT_KEYS=right,space` (Windows): those keys pressed in turn on the card with the keyboard, as the
        // keyboard sends them, its focus mark shown (Linux: PHAI_PICTURE_KEYS)
        #[cfg(windows)]
        if std::env::var_os("PHAI_CONNECT_KEYS").is_some() {
            // the keyboard on the card chosen, as Tab brings it there
            Self::card(ui, self.kind.unwrap_or(0)).focus();
        }
        #[cfg(windows)]
        for k in std::env::var("PHAI_CONNECT_KEYS").unwrap_or_default().split(',').map(str::trim).filter(|s| !s.is_empty()) {
            use windows::Win32::Foundation::{LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging as wm;
            let vk: usize = match k {
                "left" => 0x25,
                "up" => 0x26,
                "right" => 0x27,
                "down" => 0x28,
                "space" => 0x20,
                _ => continue,
            };
            unsafe {
                let to = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus();
                // the focus marks shown, as after a key (UIS_CLEAR, UISF_HIDEFOCUS)
                wm::SendMessageW(ui.hwnd, 0x0127 /* WM_CHANGEUISTATE */, Some(WPARAM(2 | (1 << 16))), Some(LPARAM(0)));
                wm::SendMessageW(to, wm::WM_KEYDOWN, Some(WPARAM(vk)), Some(LPARAM(0)));
            }
        }
        // `PHAI_CONNECT_TEST`: Test connection pressed too.
        if std::env::var_os("PHAI_CONNECT_TEST").is_some() {
            self.test_clicked(ui);
        }
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }

    fn mysql_clicked(&mut self, ui: &AddConnectionUi) {
        self.set_kind(ui, 0);
    }

    fn postgres_clicked(&mut self, ui: &AddConnectionUi) {
        self.set_kind(ui, 1);
    }

    fn sqlite_clicked(&mut self, ui: &AddConnectionUi) {
        self.set_kind(ui, 2);
    }

    fn browse_clicked(&mut self, ui: &AddConnectionUi) {
        let start = ui.file.text();
        let name = if start.trim().is_empty() { "data.db" } else { start.trim() };
        #[cfg(windows)]
        let chosen = crate::file_dialog_pub(ui.hwnd, true, "SQLite (*.db; *.sqlite; *.sqlite3)", "*.db;*.sqlite;*.sqlite3", name);
        #[cfg(not(windows))]
        let chosen = ui.save_file("SQLite|*.db;*.sqlite;*.sqlite3", name);
        if let Some(p) = chosen {
            ui.file.set_text(&p.to_string_lossy());
        }
    }

    fn test_clicked(&mut self, ui: &AddConnectionUi) {
        let c = self.read(ui);
        let probe_words = c.clone();
        let name = c.kind.name();
        match phai_ui::dialogs::wait_for(Some(ui.hwnd), &tf("Add Connection - {0}", &[&name]), t("Connecting..."), move |_| c.test()) {
            Some(Ok(version)) => ui.say.set_text(&tf("It answers: {0} {1}", &[&name, &version])),
            Some(Err(e)) => ui.say.set_text(&said_of(&probe_words, &e)),
            None => {}
        }
    }

    fn ok_clicked(&mut self, ui: &AddConnectionUi) {
        let c = self.read(ui);
        if c.host.is_empty() {
            ui.say.set_text(if c.kind == Kind::Sqlite { t("Choose or name a file first") } else { t("Name the server first") });
            return;
        }
        self.chosen = Some(c);
        ui.close();
    }

    fn cancel_clicked(&mut self, ui: &AddConnectionUi) {
        self.chosen = None;
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_connection_says_what_to_check() {
        let c = Connection { host: "localhost".into(), port: 5432, kind: Kind::Postgres, ..Default::default() };
        let said = said_of(&c, "No connection could be made because the target machine actively refused it. (os error 10061)");
        assert!(said.contains("localhost:5432") && said.contains("PostgreSQL"), "{said}");
        assert_eq!(said_of(&c, "password authentication failed"), "password authentication failed", "other words as they are");
    }

    /// A card's port and user follow it while they are some database's own (or none); typed ones stay.
    #[test]
    fn a_card_s_port_and_user_follow_it_unless_typed() {
        assert_eq!(defaults_for(Kind::Postgres, "3306", "root"), (Some("5432".into()), Some("postgres")));
        assert_eq!(defaults_for(Kind::MySql, "", ""), (Some("3306".into()), Some("root")));
        assert_eq!(defaults_for(Kind::MySql, "3307", "ann"), (None, None), "typed: kept");
    }
}
