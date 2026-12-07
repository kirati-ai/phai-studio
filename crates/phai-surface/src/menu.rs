//! A menu that drops down from a button, as a web browser's ⋮ menu does: rows with an icon,
//! words and their shortcut keys, lines between groups, and rows of small buttons (zoom: − 100% +).
//! The program opens it ([`crate::Live::menu`]) under its button; phai-app draws it over the form,
//! lights the row under the pointer, sends a click on a row to the program (`Program::menu`) and
//! closes it on a click outside or Escape. The owner, 2026-12-04: "คลิกแล้ว มีเมนู ด้านข้าง แบบนี้
//! เอาทั้งหมดเลย ถ้าเป็นไปได้".

use crate::{fit, rgba, Painter, Rect, Theme};

/// One row of a menu.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuItem {
    /// What a click on it sends the program; empty with no words: a line between groups.
    pub id: String,
    pub words: String,
    /// Phai's icon before the words (none: room left for one).
    pub icon: String,
    /// Its shortcut, shown quietly on the right (`Ctrl+T`).
    pub keys: String,
    /// Small buttons on the right of the row, (id, words): an empty id is words only (`100%`); words
    /// starting with `@` are Phai's icon of that name.
    pub parts: Vec<(String, String)>,
    /// The choice in force among a few (a file manager's view): a dot of the accent at its end.
    pub checked: bool,
    /// Not to be chosen now (วาง with nothing copied): its words quiet, a click does nothing.
    pub off: bool,
}

impl MenuItem {
    pub fn new(id: &str, words: &str) -> MenuItem {
        MenuItem { id: id.into(), words: words.into(), ..MenuItem::default() }
    }
    /// A line between groups.
    pub fn line() -> MenuItem {
        MenuItem::default()
    }
    pub fn icon(mut self, name: &str) -> MenuItem {
        self.icon = name.into();
        self
    }
    pub fn keys(mut self, k: &str) -> MenuItem {
        self.keys = k.into();
        self
    }
    pub fn parts(mut self, parts: &[(&str, &str)]) -> MenuItem {
        self.parts = parts.iter().map(|(i, w)| (i.to_string(), w.to_string())).collect();
        self
    }
    /// With the dot of the choice in force (`on`).
    pub fn checked(mut self, on: bool) -> MenuItem {
        self.checked = on;
        self
    }
    /// Not to be chosen now (`off`).
    pub fn off(mut self, off: bool) -> MenuItem {
        self.off = off;
        self
    }
    fn is_line(&self) -> bool {
        self.id.is_empty() && self.words.is_empty()
    }
}

/// A menu open in the window: its rows, its top-right corner (under the button that opened it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Menu {
    pub items: Vec<MenuItem>,
    pub right: i32,
    pub top: i32,
    pub width: i32,
    /// The menu bar's title that opened it (its menu's name), lit while it is open; empty when a
    /// button opened it.
    pub from: String,
}

/// What a click does to an open menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuHit {
    /// A row chosen: its id (the menu closes).
    Item(String),
    /// One of a row's small buttons: its id; the menu stays open (zoom − +, as Chrome's).
    Part(String),
    /// On the menu but on nothing to choose (a line, its words): it stays open.
    Inside,
    /// Outside it: it closes.
    Outside,
}

/// A menu's row: 30 px for Studio's own size, the desktop's when the program follows it.
fn row() -> i32 {
    crate::desktop::room(30)
}
const LINE: i32 = 9;
const PAD: i32 = 8;
const PART_W: i32 = 42;

/// The letters of `words` that take room (Thai marks above and below do not).
fn letters(words: &str) -> i32 {
    words.chars().filter(|c| !matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)).count() as i32
}

/// A small button's width for its words: 8 px a letter (Thai marks not counted) and room round them.
fn part_w(words: &str) -> i32 {
    (letters(words) * crate::desktop::room(8) + 18).max(PART_W)
}

/// How wide a shortcut's keys are drawn as small caps (`Ctrl+Shift+N`: three caps, 4 apart).
fn caps_w(keys: &str) -> i32 {
    keys.split('+').map(|k| letters(k) * 6 + 10).sum::<i32>() + 4 * (keys.split('+').count() as i32 - 1)
}

/// A title of a menu bar: the name of its menu in the form (`[[menu]] label = "file"`), or what a
/// click on it means to the program (`start`, `clock`); its words; Phai's icon before them; and
/// whether it sits at the bar's right end (the language, the sound, the clock: a top bar's status).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarTitle {
    pub name: String,
    pub words: String,
    pub icon: String,
    pub right: bool,
}

/// A menu bar's titles from its panel's words, one a line: `file | ไฟล์` (the menu's name, then
/// the words shown); a line of words alone is both. Words starting with `@` begin with Phai's
/// icon of that name (`start | @mark ไผ่`, `sound | @sound-16 40%`, `lang | @lang-th`). A line `>`
/// sends the titles after it to the bar's right end, in their order (a desktop's top bar: the
/// language, the sound, the clock).
pub fn bar_titles(text: &str) -> Vec<BarTitle> {
    let mut right = false;
    let mut v = Vec::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if l == ">" {
            right = true;
            continue;
        }
        let (name, words) = match l.split_once('|') {
            Some((name, words)) => (name.trim(), words.trim()),
            None => (l, l),
        };
        let (icon, words) = match words.strip_prefix('@') {
            Some(rest) => match rest.split_once(char::is_whitespace) {
                Some((icon, w)) => (icon, w.trim()),
                None => (rest, ""),
            },
            None => ("", words),
        };
        // a line without `|` is named by its words, or by its icon when it has no words
        let name = if l.contains('|') { name } else if words.is_empty() { icon } else { words };
        v.push(BarTitle { name: name.to_string(), words: words.to_string(), icon: icon.to_string(), right });
    }
    v
}

/// A title's width: 8 px a letter, room round them, 20 more for an icon (an icon alone: 32).
fn title_w(t: &BarTitle) -> i32 {
    match (t.icon.is_empty(), t.words.is_empty()) {
        (false, true) => 32,
        (false, false) => letters(&t.words) * 8 + 22 + 20,
        _ => letters(&t.words) * 8 + 22,
    }
}

/// Each title's place in a menu bar `r`: the left ones side by side from its left, the right ones
/// from its right end; a left title that would run into the right ones is not shown (None), nor
/// a right one past the bar's left edge, so a narrow window keeps its status and loses menus last
/// to first.
pub fn bar_places(r: Rect, titles: &[BarTitle]) -> Vec<Option<Rect>> {
    let h = (r.h - 6).clamp(1, 26);
    let y = r.y + (r.h - h) / 2;
    let mut places = vec![None; titles.len()];
    let mut x = r.right() - 6;
    for (i, t) in titles.iter().enumerate().rev().filter(|(_, t)| t.right) {
        let w = title_w(t);
        if x - w < r.x + 6 {
            break;
        }
        x -= w;
        places[i] = Some(Rect::new(x, y, w, h));
        x -= 2;
    }
    let end = x - 6;
    let mut x = r.x + 6;
    for (i, t) in titles.iter().enumerate().filter(|(_, t)| !t.right) {
        let w = title_w(t);
        if x + w > end {
            break;
        }
        places[i] = Some(Rect::new(x, y, w, h));
        x += w + 2;
    }
    places
}

/// Draws a menu bar: its titles, the one whose menu is open (`open`) on a light pill, the one
/// under the pointer (`lit`, 0 to 1) a fainter one; a thin line under the bar.
pub fn draw_bar(p: &mut dyn Painter, r: Rect, titles: &[BarTitle], open: &str, t: &Theme, lit: &dyn Fn(usize) -> f32) {
    p.fill(Rect::new(r.x, r.bottom() - 1, r.w, 1), if t.glass { rgba(150, 255, 200, 34) } else { t.lit(60) });
    for (i, (title, place)) in titles.iter().zip(bar_places(r, titles)).enumerate() {
        let Some(place) = place else { continue };
        let on = !open.is_empty() && title.name == open;
        let k = if on { 1.0 } else { lit(i) * 0.6 };
        if k > 0.01 {
            let a = (if t.glass { 40.0 } else { 34.0 } * k) as u8;
            p.round(place, 7.0, &mut |_, _, _| t.lit(a));
        }
        let size = crate::desktop::or_own(13.0);
        let iy = place.y + (place.h - 16) / 2;
        if title.words.is_empty() {
            p.icon(&title.icon, place.x + (place.w - 16) / 2, iy, t.text);
            continue;
        }
        let words = fit(p, &title.words, size, false, (place.w - 12) as f32);
        let w = p.width(&words, size, false) as i32;
        let base = place.y + (place.h as f32 / 2.0 + size * 0.42).round() as i32;
        let x = if title.icon.is_empty() {
            place.x + (place.w - w) / 2
        } else {
            let left = place.x + (place.w - w - 20) / 2;
            p.icon(&title.icon, left, iy, t.text);
            left + 20
        };
        p.text(&words, size, x, base, t.text, false);
    }
}

/// The bar's words with title `name`'s words changed to `words` (its icon kept): a clock's minute
/// turning, the sound's level. The words as they were when no title has that name. A `@` the new
/// words start with is dropped (it would read as an icon), a line break or `|` is a space.
pub fn set_bar_words(text: &str, name: &str, words: &str) -> String {
    let words = words.trim_start_matches('@');
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        let t = bar_titles(l);
        match t.first() {
            Some(t) if l != ">" && t.name == name => {
                let icon = if t.icon.is_empty() { String::new() } else { format!("@{} ", t.icon) };
                out.push(format!("{name} | {icon}{}", words.replace(['\n', '\r', '|'], " ")).trim_end().to_string());
            }
            _ => out.push(line.to_string()),
        }
    }
    out.join("\n")
}

impl Menu {
    /// A menu whose top-right corner is at (`right`, `top`).
    pub fn new(items: Vec<MenuItem>, right: i32, top: i32) -> Menu {
        Menu { items, right, top, width: 320, from: String::new() }
    }

    /// The menu of the menu bar's title `name`, dropping from under the title's place `title`
    /// (its top-left corner at the title's bottom-left), as wide as its rows need.
    pub fn from_bar(items: Vec<MenuItem>, name: &str, title: Rect) -> Menu {
        let widest = items.iter().map(|i| letters(&i.words) * 8 + if i.keys.is_empty() { 0 } else { caps_w(&i.keys) + 24 }).max().unwrap_or(0);
        let width = (widest + 72).clamp(200, 360);
        Menu { items, right: title.x - 4 + width, top: title.bottom() + 4, width, from: name.into() }
    }

    /// The menu's paper and each row's place in a window `area` (kept inside it).
    pub fn places(&self, area: Rect) -> (Rect, Vec<Rect>) {
        let h: i32 = PAD * 2 + self.items.iter().map(|i| if i.is_line() { LINE } else { row() }).sum::<i32>();
        let x = (self.right - self.width).clamp(area.x, (area.right() - self.width).max(area.x));
        let y = if self.top + h > area.bottom() { (area.bottom() - h).max(area.y) } else { self.top };
        let paper = Rect::new(x, y, self.width, h);
        let mut rows = Vec::new();
        let mut at = y + PAD;
        for i in &self.items {
            let rh = if i.is_line() { LINE } else { row() };
            rows.push(Rect::new(x + 6, at, self.width - 12, rh));
            at += rh;
        }
        (paper, rows)
    }

    /// Where the small buttons of a row are, right to left from its end.
    /// Each is wide enough for its words (`English` wider than `−`), at least 42 px.
    pub fn part_rects(row: Rect, parts: &[(String, String)]) -> Vec<Rect> {
        let widths: Vec<i32> = parts.iter().map(|(_, w)| part_w(w)).collect();
        let mut x = row.right() - 8 - widths.iter().sum::<i32>();
        widths
            .iter()
            .map(|w| {
                let r = Rect::new(x, row.y + 3, w - 2, row.h - 6);
                x += w;
                r
            })
            .collect()
    }

    /// What is at (x, y): a row, one of its buttons, the menu itself, or outside it.
    pub fn hit(&self, area: Rect, x: i32, y: i32) -> MenuHit {
        let (paper, rows) = self.places(area);
        if !paper.contains(x, y) {
            return MenuHit::Outside;
        }
        for (item, r) in self.items.iter().zip(rows) {
            if !r.contains(x, y) || item.is_line() {
                continue;
            }
            if !item.parts.is_empty() {
                for ((id, _), pr) in item.parts.iter().zip(Menu::part_rects(r, &item.parts)) {
                    if pr.contains(x, y) && !id.is_empty() {
                        return MenuHit::Part(id.clone());
                    }
                }
                return MenuHit::Inside;
            }
            if item.off {
                return MenuHit::Inside;
            }
            return MenuHit::Item(item.id.clone());
        }
        MenuHit::Inside
    }

    /// The spring to light for the pointer at (x, y): `menu#<id>` of what a click there would choose.
    pub fn hover_key(&self, area: Rect, x: i32, y: i32) -> Option<String> {
        match self.hit(area, x, y) {
            MenuHit::Item(id) | MenuHit::Part(id) => Some(format!("menu#{id}")),
            _ => None,
        }
    }
}

/// Draws an open menu over the window; `lit(id)` is how lit a row or button is (0 to 1).
pub fn draw(p: &mut dyn Painter, m: &Menu, area: Rect, t: &Theme, lit: &dyn Fn(&str) -> f32) {
    let (paper, rows) = m.places(area);
    // a soft shadow, then the paper and its rim
    for (g, a) in [(6, 10u8), (4, 16), (2, 24)] {
        let s = Rect::new(paper.x - g, paper.y - g + 3, paper.w + 2 * g, paper.h + 2 * g);
        p.round(s, 12.0 + g as f32, &mut |_, _, _| rgba(0, 0, 0, a));
    }
    let (bg, rim) = (Theme::solid(t.menu), rgba(t.rim.0, t.rim.1, t.rim.2, 60));
    p.round(paper, 10.0, &mut |_, _, d| if d > -1.2 { rim } else { bg });
    for (item, r) in m.items.iter().zip(rows) {
        if item.is_line() {
            p.fill(Rect::new(r.x + 8, r.y + r.h / 2, r.w - 16, 1), rgba(t.dim.0, t.dim.1, t.dim.2, 60));
            continue;
        }
        let size = crate::desktop::or_own(13.0);
        let base = r.y + (r.h as f32 / 2.0 + size * 0.42).round() as i32;
        if item.parts.is_empty() && !item.off {
            let k = lit(&item.id);
            if k > 0.01 {
                p.round(r, 8.0, &mut |_, _, _| t.lit((30.0 * k.min(1.2)) as u8));
            }
        }
        if !item.icon.is_empty() {
            p.icon(&format!("{}-16", item.icon), r.x + 12, r.y + (r.h - 16) / 2, t.dim);
        }
        let keys_w = if item.keys.is_empty() { 0 } else { caps_w(&item.keys) + 14 };
        let parts_w = item.parts.iter().map(|(_, w)| part_w(w)).sum::<i32>() + (if item.parts.is_empty() { 0 } else { 12 });
        // the choice in force: a dot of the accent at the row's end (its keys before it)
        let dot_w = if item.checked { 18 } else { 0 };
        if item.checked {
            let a = t.accent;
            p.round(Rect::new(r.right() - 16, r.y + r.h / 2 - 3, 6, 6), 3.0, &mut |_, _, _| rgba(a.0, a.1, a.2, 255));
        }
        let words = fit(p, &item.words, size, false, (r.w - 44 - keys_w - parts_w - dot_w) as f32);
        p.text(&words, size, r.x + 42, base, if item.off { t.dim } else { t.text }, false);
        if keys_w > 0 {
            // each key a small cap with a faint rim (Ctrl, Shift, N), right to left from the end
            let keys: Vec<&str> = item.keys.split('+').collect();
            let mut x = r.right() - 10 - dot_w - caps_w(&item.keys);
            let cap_h = 18;
            let cy = r.y + (r.h - cap_h) / 2;
            for k in keys {
                let cw = letters(k) * 6 + 10;
                let cap = Rect::new(x, cy, cw, cap_h);
                p.round(cap, 4.0, &mut |_, _, d| if d > -1.0 { rgba(t.dim.0, t.dim.1, t.dim.2, 90) } else { rgba(t.dim.0, t.dim.1, t.dim.2, 22) });
                let w = p.width(k, crate::desktop::or_own(11.0), false) as i32;
                p.text(k, crate::desktop::or_own(11.0), cap.x + (cw - w) / 2, cap.y + 13, t.dim, false);
                x += cw + 4;
            }
        }
        for ((id, words), pr) in item.parts.iter().zip(Menu::part_rects(r, &item.parts)) {
            if !id.is_empty() {
                let k = lit(id);
                p.round(pr, 8.0, &mut |_, _, d| if d > -1.2 { t.lit(50) } else { t.lit((14.0 + 30.0 * k.min(1.2)) as u8) });
            }
            if let Some(icon) = words.strip_prefix('@') {
                p.icon(&format!("{icon}-16"), pr.x + (pr.w - 16) / 2, pr.y + (pr.h - 16) / 2, t.text);
            } else {
                let w = p.width(words, size, false) as i32;
                p.text(words, size, pr.x + (pr.w - w) / 2, base, if id.is_empty() { t.dim } else { t.text }, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The choice in force has its dot; a row that is off cannot be chosen.
    #[test]
    fn a_checked_row_and_one_that_is_off() {
        let m = Menu::new(vec![MenuItem::new("large", "ไอคอนใหญ่").checked(true), MenuItem::new("paste", "วาง").off(true)], 400, 0);
        let area = Rect::new(0, 0, 400, 300);
        let (_, rows) = m.places(area);
        assert_eq!(m.hit(area, rows[0].x + 20, rows[0].y + 5), MenuHit::Item("large".into()));
        assert_eq!(m.hit(area, rows[1].x + 20, rows[1].y + 5), MenuHit::Inside, "off: nothing chosen");
    }

    fn sample() -> Menu {
        Menu::new(
            vec![
                MenuItem::new("new_tab", "แท็บใหม่").keys("Ctrl+T"),
                MenuItem::line(),
                MenuItem::new("zoom", "ซูม").parts(&[("zoom_out", "−"), ("", "100%"), ("zoom_in", "+")]),
                MenuItem::new("quit", "ออก"),
            ],
            1090,
            85,
        )
    }

    /// A desktop's top bar (phai-os's request 6, phai-display's `menubar` by hand): the bamboo with
    /// its words, the menus, and at the right end the language, the sound and the clock; on a
    /// narrow bar the menus go first, the status stays; the clock's words change alone.
    #[test]
    fn a_top_bar_with_icons_and_a_right_end() {
        let text = "start | @mark ไผ่
file | ไฟล์
edit | แก้ไข
>
@lang-th
sound | @sound-16 40%
clock | อา. 6 ธ.ค.  14:05";
        let t = bar_titles(text);
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["start", "file", "edit", "lang-th", "sound", "clock"]);
        assert_eq!((t[0].icon.as_str(), t[0].words.as_str(), t[0].right), ("mark", "ไผ่", false));
        assert_eq!((t[3].icon.as_str(), t[3].words.as_str(), t[3].right), ("lang-th", "", true));
        assert!(t[5].right && t[5].icon.is_empty());
        let r = Rect::new(0, 0, 1280, 28);
        let p = bar_places(r, &t);
        let p: Vec<Rect> = p.into_iter().map(|p| p.expect("all fit on a wide bar")).collect();
        assert_eq!(p[5].right(), 1280 - 6, "the clock at the right end");
        assert!(p[3].right() < p[4].x && p[4].right() < p[5].x, "the right end in order");
        assert!(p[0].x == 6 && p[0].right() < p[1].x, "the bamboo first");
        assert_eq!(p[3].w, 32, "an icon alone");
        // narrow: the menus give way from the last, the status stays
        let p = bar_places(Rect::new(0, 0, 420, 28), &t);
        assert!(p[3].is_some() && p[4].is_some() && p[5].is_some());
        assert!(p[2].is_none());
        let left_end = p.iter().take(3).flatten().map(|r| r.right()).max().unwrap_or(0);
        assert!(left_end < p[3].unwrap().x, "nothing overlaps");
        // tiny: nothing runs past the bar
        for w in [0, 10, 60, 200] {
            let r = Rect::new(0, 0, w, 28);
            assert!(bar_places(r, &t).iter().flatten().all(|p| p.x >= 6 && p.right() <= w - 6), "{w}");
        }
        // the clock's minute turns, the sound's level changes; nothing else does
        let t2 = set_bar_words(text, "clock", "อา. 6 ธ.ค.  14:06");
        let t2 = set_bar_words(&t2, "sound", "@55%
|x");
        let b = bar_titles(&t2);
        assert_eq!(b[5].words, "อา. 6 ธ.ค.  14:06");
        assert_eq!((b[4].icon.as_str(), b[4].words.as_str()), ("sound-16", "55%  x"));
        assert_eq!(&b[..4], &t[..4]);
        assert_eq!(set_bar_words(text, "nothing", "x"), text);
        // an old bar, one title a line, is as before
        let old = bar_titles("file | ไฟล์
แก้ไข");
        assert_eq!((old[1].name.as_str(), old[1].words.as_str(), old[1].right), ("แก้ไข", "แก้ไข", false));
    }

    #[test]
    fn a_menu_drops_from_its_button_and_finds_its_rows() {
        let m = sample();
        let area = Rect::new(0, 0, 1100, 720);
        let (paper, rows) = m.places(area);
        assert_eq!((paper.right(), paper.y), (1090, 85), "its top-right corner under the button");
        assert_eq!(paper.h, 8 * 2 + 30 * 3 + 9);
        assert_eq!(m.hit(area, rows[0].x + 50, rows[0].y + 10), MenuHit::Item("new_tab".into()));
        assert_eq!(m.hit(area, rows[1].x + 50, rows[1].y + 5), MenuHit::Inside, "a line is nothing to choose");
        let parts = Menu::part_rects(rows[2], &m.items[2].parts);
        assert!(Menu::part_rects(rows[2], &[("en".into(), "English".into())])[0].w > parts[0].w, "English wider than −");
        assert_eq!(m.hit(area, parts[2].x + 5, parts[2].y + 5), MenuHit::Part("zoom_in".into()), "a small button: the menu stays");
        assert_eq!(m.hit(area, parts[1].x + 5, parts[1].y + 5), MenuHit::Inside, "100% is words only");
        assert_eq!(m.hit(area, rows[2].x + 20, rows[2].y + 10), MenuHit::Inside, "the zoom row's own words");
        assert_eq!(m.hit(area, 10, 10), MenuHit::Outside);
        assert_eq!(m.hover_key(area, rows[3].x + 50, rows[3].y + 10), Some("menu#quit".into()));
        // a window too short: the menu moves up to stay inside
        let small = Rect::new(0, 0, 400, 150);
        let (paper, _) = m.places(small);
        assert!(paper.y >= 0 && paper.bottom() <= 150 && paper.x >= 0);
    }
}
