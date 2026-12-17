//! Tools > Keyboard Shortcuts, as Visual Studio's Options > Environment > Keyboard: any menu
//! command given a key of one's own - pressed in a box, assigned, kept in the settings as
//! `keymap = id:Ctrl+Shift+K;id:F6`. A key given here comes before Phai Studio's own; the menus
//! show it.
//!
//! The window is keymap.phf (keymap_ui.rs on Windows, os/keymap_ui.rs on Linux, both written by Studio), the same
//! on both systems: the IDE opens it over itself with every menu command, Linux alone with
//! `phai-studio --keymap [FILE]` (the commands read from FILE, a line each: id, name, where, keys, by tabs - the
//! IDE's menus are Windows' until its main window is a form). What if: hundreds of commands (the list filled once
//! a search, the best first, as Search's); every key pressed (a modifier alone waits for its key; a key that has
//! no name, or one that would type, is said and not taken); a key another command has (taken from it, and said);
//! Thai names (matched as written); the window closed (what was assigned is kept as it was assigned, at once).
//! `PHAI_KEYMAP_KEYS=Ctrl+Shift+K`: those keys pressed in the box as it opens (`PHAI_KEYMAP_ASSIGN=1`: and assigned
//! to the first command); `PHAI_ASK_SHOT=FILE.png`
//! (Windows): photographed, then closed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use std::sync::Mutex;

use crate::keymap_ui::{KeymapEvents, KeymapUi};
use crate::search::{Found, Target};
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};

/// A key with its modifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Combo {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// The virtual-key code.
    pub vk: u16,
}

fn key_name(vk: u16) -> Option<String> {
    Some(match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x20 => "Space".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => return None,
    })
}

impl Combo {
    /// As the menus write it: `Ctrl+Shift+K`.
    pub fn text(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        s.push_str(&key_name(self.vk).unwrap_or_else(|| format!("#{}", self.vk)));
        s
    }

    /// Read back from [`text`].
    pub fn parse(s: &str) -> Option<Combo> {
        let mut c = Combo { ctrl: false, shift: false, alt: false, vk: 0 };
        let parts: Vec<&str> = s.split('+').collect();
        // `Ctrl++` would split into an empty last part: none of the keys here is `+`.
        let (key, mods) = parts.split_last()?;
        for m in mods {
            match m.trim().to_ascii_lowercase().as_str() {
                "ctrl" => c.ctrl = true,
                "shift" => c.shift = true,
                "alt" => c.alt = true,
                _ => return None,
            }
        }
        let key = key.trim();
        c.vk = (1u16..=0xFE).find(|vk| key_name(*vk).is_some_and(|n| n.eq_ignore_ascii_case(key)))?;
        Some(c)
    }

    /// A key alone - a letter with no Ctrl or Alt - would type; it cannot be a shortcut.
    pub fn usable(&self) -> bool {
        self.ctrl || self.alt || (0x70..=0x87).contains(&self.vk)
    }
}

/// The keys given to commands: `id:Ctrl+Shift+K;id:F6` read.
pub fn read(text: &str) -> Vec<(i32, Combo)> {
    text.split(';')
        .filter_map(|pair| {
            let (id, keys) = pair.split_once(':')?;
            Some((id.trim().parse().ok()?, Combo::parse(keys)?))
        })
        .collect()
}

pub fn write(map: &[(i32, Combo)]) -> String {
    map.iter().map(|(id, c)| format!("{id}:{}", c.text())).collect::<Vec<_>>().join(";")
}

/// The keys as the settings have them, read once and again after a change.
static MAP: Mutex<Option<Vec<(i32, Combo)>>> = Mutex::new(None);

fn map() -> Vec<(i32, Combo)> {
    let mut m = MAP.lock().unwrap_or_else(|e| e.into_inner());
    m.get_or_insert_with(|| read(&crate::setting_pub("keymap").unwrap_or_default())).clone()
}

/// Read again from the settings - after Options > Import.
pub fn reload() {
    *MAP.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The command given the key down now, if one was.
#[cfg(windows)]
pub fn command_for(vk: u16) -> Option<i32> {
    use windows::Win32::UI::Input::KeyboardAndMouse as km;
    let down = |k: i32| unsafe { km::GetKeyState(k) } < 0;
    let now = Combo { ctrl: down(0x11), shift: down(0x10), alt: down(0x12), vk };
    map().into_iter().find(|(_, c)| *c == now).map(|(id, _)| id)
}

/// The key given to `id` here, for the menus to show in place of their own.
pub fn key_of(id: i32) -> Option<String> {
    map().into_iter().find(|(i, _)| *i == id).map(|(_, c)| c.text())
}

/// The window: every command, those the search shows, the keys given here, the keys pressed in the box.
pub struct Keymap {
    all: Vec<Found>,
    shown: Vec<Found>,
    map: Vec<(i32, Combo)>,
    pressed: Option<Combo>,
}

impl Keymap {
    pub fn new(commands: Vec<Found>) -> Keymap {
        Keymap { all: commands, shown: vec![], map: map(), pressed: None }
    }

    /// The list again for the words in the search box, the row at `keep` chosen when it is still there.
    fn refill(&mut self, ui: &KeymapUi) {
        let keep = self.chosen(ui);
        let q = ui.find.text();
        self.shown = if q.trim().is_empty() { self.all.clone() } else { crate::search::matches(&self.all, &q) };
        ui.commands.begin_update();
        ui.commands.items_clear();
        for f in &self.shown {
            ui.commands.items_add(&[&f.name, &f.place, &self.keys_of(f)]);
        }
        ui.commands.end_update();
        if let Some(at) = keep.and_then(|id| self.shown.iter().position(|f| f.target == Target::Command(id))) {
            ui.commands.select(at);
            ui.commands.ensure_visible(at);
        }
    }

    /// A command's key as the list shows it: the one given here (marked *), else Phai Studio's own.
    fn keys_of(&self, f: &Found) -> String {
        let id = match f.target {
            Target::Command(id) => id,
            _ => 0,
        };
        self.map.iter().find(|(i, _)| *i == id).map(|(_, c)| format!("{} *", c.text())).unwrap_or_else(|| f.keys.clone())
    }

    fn chosen(&self, ui: &KeymapUi) -> Option<i32> {
        match self.shown.get(ui.commands.selected_index()?)?.target {
            Target::Command(id) => Some(id),
            _ => None,
        }
    }

    fn name_of(&self, id: i32) -> Option<&str> {
        self.all.iter().find(|f| f.target == Target::Command(id)).map(|f| f.name.as_str())
    }

    fn save(&mut self) {
        crate::remember_setting_pub("keymap", &write(&self.map));
        *MAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.map.clone());
        #[cfg(windows)]
        if let Some(s) = crate::studio() {
            s.rebuild_menu_pub();
        }
    }

    /// Keys pressed in the box: kept, and who has them now said.
    fn press(&mut self, ui: &KeymapUi, c: Combo) {
        if key_name(c.vk).is_none() {
            self.pressed = None;
            ui.keys.set_text("");
            ui.said.set_text(&tf("{0} cannot be a shortcut", &[&c.text()]));
            return;
        }
        self.pressed = Some(c);
        let now = c.text();
        ui.keys.set_text(&now);
        // Who has it now, as Visual Studio says "Shortcut currently used by".
        let used = self.map.iter().find(|(_, k)| *k == c).and_then(|(i, _)| self.name_of(*i).map(str::to_string));
        let used = used.or_else(|| self.all.iter().find(|f| f.keys == now && !self.map.iter().any(|(i, _)| f.target == Target::Command(*i))).map(|f| f.name.clone()));
        ui.said.set_text(&match used {
            Some(name) => tf("{0} is used by {1} now", &[&now, &name]),
            None => tf("{0} is free", &[&now]),
        });
    }
}

#[cfg_attr(windows, allow(dead_code))]
/// The commands of `--keymap FILE` (Linux): a line each - id, name, where, keys - by tabs; others left out.
pub fn commands_of(text: &str) -> Vec<Found> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let id = p.next()?.trim().parse().ok()?;
            let name = p.next()?.trim().to_string();
            Some(Found { name, place: p.next().unwrap_or("").trim().to_string(), keys: p.next().unwrap_or("").trim().to_string(), target: Target::Command(id) })
        })
        .collect()
}

impl KeymapEvents for Keymap {
    fn loaded(&mut self, ui: &KeymapUi) {
        self.refill(ui);
        ui.find.focus();
        // `PHAI_KEYMAP_KEYS=Ctrl+Shift+K`: those keys pressed in the box, the first command chosen - for a picture
        if let Some(c) = std::env::var("PHAI_KEYMAP_KEYS").ok().and_then(|k| Combo::parse(&k)) {
            if !self.shown.is_empty() {
                ui.commands.select(0);
            }
            self.press(ui, c);
            // `PHAI_KEYMAP_ASSIGN=1`: and assigned to it, as Assign does
            if std::env::var_os("PHAI_KEYMAP_ASSIGN").is_some() {
                self.assign_clicked(ui);
            }
        }
    }

    fn shown(&mut self, ui: &KeymapUi) {
        // `PHAI_ASK_SHOT=<file.png>` (Windows): photographed as it opens, then closed - checked by picture
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            std::env::remove_var("PHAI_ASK_SHOT");
            let _ = phai_ui::shot::save(ui.hwnd, std::path::Path::new(&to));
            ui.close();
        }
    }

    fn find_changed(&mut self, ui: &KeymapUi) {
        self.refill(ui);
    }

    fn command_chosen(&mut self, ui: &KeymapUi) {}

    fn keys_pressed(&mut self, ui: &KeymapUi, e: &phai_ui::events::KeyEventArgs) {
        // Tab still moves on; Enter assigns and Escape closes (the window's); the rest are the box's keys
        if matches!(e.key, 0x09 | 0x0D | 0x1B) && !e.ctrl && !e.alt {
            return;
        }
        e.set_handled();
        // modifiers alone wait for the key with them
        if matches!(e.key, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
            return;
        }
        self.press(ui, Combo { ctrl: e.ctrl, shift: e.shift, alt: e.alt, vk: e.key });
    }

    fn assign_clicked(&mut self, ui: &KeymapUi) {
        match (self.chosen(ui), self.pressed) {
            (Some(cmd), Some(c)) if c.usable() => {
                // The key taken from whatever had it here before.
                let before = self.map.iter().find(|(i, k)| *k == c && *i != cmd).map(|(i, _)| *i);
                self.map.retain(|(i, k)| *i != cmd && *k != c);
                self.map.push((cmd, c));
                self.save();
                let name = self.name_of(cmd).unwrap_or_default().to_string();
                let said = match before.and_then(|b| self.name_of(b)) {
                    Some(other) => tf("{0} is {1} now - {2} no longer has it", &[&c.text(), &name, &other]),
                    None => tf("{0} is {1} now", &[&c.text(), &name]),
                };
                ui.said.set_text(&said);
                self.refill(ui);
            }
            (None, _) => ui.said.set_text(t("Choose a command in the list first.")),
            _ => ui.said.set_text(t("Press keys with Ctrl or Alt, or a function key, in the box first.")),
        }
    }

    fn remove_clicked(&mut self, ui: &KeymapUi) {
        if let Some(cmd) = self.chosen(ui) {
            self.map.retain(|(i, _)| *i != cmd);
            self.save();
            ui.said.set_text(t("Its own key back, as Phai Studio has it."));
            self.refill(ui);
        }
    }

    fn reset_clicked(&mut self, ui: &KeymapUi) {
        self.map.clear();
        self.save();
        ui.said.set_text(t("Every command has Phai Studio's own keys again."));
        self.refill(ui);
    }

    fn close_clicked(&mut self, ui: &KeymapUi) {
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_written_and_read_back() {
        let c = Combo { ctrl: true, shift: true, alt: false, vk: 0x4B };
        assert_eq!(c.text(), "Ctrl+Shift+K");
        assert_eq!(Combo::parse("Ctrl+Shift+K"), Some(c));
        assert_eq!(Combo::parse("ctrl+F5").map(|c| c.text()), Some("Ctrl+F5".to_string()));
        assert_eq!(Combo::parse("Alt+,").map(|c| c.vk), Some(0xBC));
        assert_eq!(Combo::parse("Hyper+K"), None);
        assert!(!Combo::parse("K").unwrap().usable() && Combo::parse("F6").unwrap().usable());
        let map = vec![(299, c), (102, Combo::parse("F6").unwrap())];
        assert_eq!(write(&map), "299:Ctrl+Shift+K;102:F6");
        assert_eq!(read(&write(&map)), map);
        assert_eq!(read("x:Ctrl+K;5:Nope;7:Ctrl+J"), vec![(7, Combo::parse("Ctrl+J").unwrap())]);
        // a key Windows gives no name of its own (VK_PACKET, what a typed letter of another script comes as) is no shortcut
        assert_eq!(key_name(0xE7), None);
    }

    #[test]
    fn commands_read_from_a_file_and_many_found_quickly() {
        let all = commands_of("10\tSave\tFile\tCtrl+S\nnot a line\n11\tบันทึกทั้งหมด\tไฟล์\n");
        assert_eq!(all.len(), 2);
        assert_eq!((all[1].name.as_str(), all[1].place.as_str(), all[1].keys.as_str()), ("บันทึกทั้งหมด", "ไฟล์", ""));
        // a thousand commands searched: the best first, quickly
        let many: Vec<Found> = (0..1000).map(|i| Found { name: format!("Command {i}"), place: "Menu".into(), keys: String::new(), target: Target::Command(i) }).collect();
        let at = std::time::Instant::now();
        let found = crate::search::matches(&many, "Command 99");
        assert!(found.first().is_some_and(|f| f.name == "Command 99"), "{:?}", found.first().map(|f| &f.name));
        assert!(at.elapsed().as_millis() < 500);
    }
}
