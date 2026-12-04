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

const ROW: i32 = 36;
const LINE: i32 = 13;
const PAD: i32 = 8;
const PART_W: i32 = 42;

/// A small button's width for its words: 8 px a letter (Thai marks not counted) and room round them.
fn part_w(words: &str) -> i32 {
    let letters = words.chars().filter(|c| !matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)).count() as i32;
    (letters * 8 + 18).max(PART_W)
}

impl Menu {
    /// A menu whose top-right corner is at (`right`, `top`).
    pub fn new(items: Vec<MenuItem>, right: i32, top: i32) -> Menu {
        Menu { items, right, top, width: 320 }
    }

    /// The menu's paper and each row's place in a window `area` (kept inside it).
    pub fn places(&self, area: Rect) -> (Rect, Vec<Rect>) {
        let h: i32 = PAD * 2 + self.items.iter().map(|i| if i.is_line() { LINE } else { ROW }).sum::<i32>();
        let x = (self.right - self.width).clamp(area.x, (area.right() - self.width).max(area.x));
        let y = if self.top + h > area.bottom() { (area.bottom() - h).max(area.y) } else { self.top };
        let paper = Rect::new(x, y, self.width, h);
        let mut rows = Vec::new();
        let mut at = y + PAD;
        for i in &self.items {
            let rh = if i.is_line() { LINE } else { ROW };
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
        let size = 14.0;
        let base = r.y + (r.h as f32 / 2.0 + size * 0.42).round() as i32;
        if item.parts.is_empty() {
            let k = lit(&item.id);
            if k > 0.01 {
                p.round(r, 8.0, &mut |_, _, _| t.lit((30.0 * k.min(1.2)) as u8));
            }
        }
        if !item.icon.is_empty() {
            p.icon(&format!("{}-16", item.icon), r.x + 12, r.y + (r.h - 16) / 2, t.dim);
        }
        let keys_w = if item.keys.is_empty() { 0 } else { p.width(&item.keys, 13.0, false) as i32 + 14 };
        let parts_w = item.parts.iter().map(|(_, w)| part_w(w)).sum::<i32>() + (if item.parts.is_empty() { 0 } else { 12 });
        let words = fit(p, &item.words, size, false, (r.w - 44 - keys_w - parts_w) as f32);
        p.text(&words, size, r.x + 42, base, t.text, false);
        if keys_w > 0 {
            let w = p.width(&item.keys, 13.0, false) as i32;
            p.text(&item.keys, 13.0, r.right() - 12 - w, base, t.dim, false);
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

    #[test]
    fn a_menu_drops_from_its_button_and_finds_its_rows() {
        let m = sample();
        let area = Rect::new(0, 0, 1100, 720);
        let (paper, rows) = m.places(area);
        assert_eq!((paper.right(), paper.y), (1090, 85), "its top-right corner under the button");
        assert_eq!(paper.h, 8 * 2 + 36 * 3 + 13);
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
