//! A combo (a `.phf` `combo` in a Phai form): a capsule of glass showing the item chosen and an
//! arrow; a click opens its items in a glass list under it (over it when there is no room below),
//! the one chosen lit; a click on an item chooses it and closes the list, a click elsewhere closes
//! it. ↑ ↓ Home End move through the items (the choice itself while closed, as Windows' combo does;
//! the lit item while open), Enter chooses the lit one, the wheel scrolls a long list. Its items are
//! the program's ([`crate::Live::set_items`]) or, until it sets any, the form's (`items = [...]`,
//! which Studio writes into the control's words, one a line).
//!
//! Asked by phai-os (docs/requests.md 11; the owner, 2026-12-05: "ใส่ไปให้หมด ใน display ทำเป็น
//! combobox"): แผงควบคุม's screen size and text size.

use crate::{fit, Painter, Rect, Theme};

/// A combo's items, the one chosen, whether its list is open, the item lit in it (by the keys) and
/// the first item shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Combo {
    pub items: Vec<String>,
    pub chosen: Option<usize>,
    pub open: bool,
    pub lit: Option<usize>,
    pub top: usize,
}

/// An item's height in the open list.
pub const ROW: i32 = 32;
/// At most this many items show at once; more scroll.
pub const MOST: usize = 8;

impl Combo {
    pub fn new(items: Vec<String>) -> Combo {
        Combo { items, ..Combo::default() }
    }

    /// The item chosen, if any.
    pub fn chosen_item(&self) -> Option<&str> {
        self.items.get(self.chosen?).map(String::as_str)
    }

    /// Opens the list, the item chosen lit and in view.
    pub fn open(&mut self) {
        self.open = true;
        self.lit = self.chosen.or(if self.items.is_empty() { None } else { Some(0) });
        self.keep_in_view();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.lit = None;
    }

    /// How many items show at once.
    pub fn shown(&self) -> usize {
        self.items.len().clamp(1, MOST)
    }

    fn keep_in_view(&mut self) {
        let n = self.shown();
        if let Some(i) = self.lit {
            if i < self.top {
                self.top = i;
            } else if i >= self.top + n {
                self.top = i + 1 - n;
            }
        }
        self.top = self.top.min(self.items.len().saturating_sub(n));
    }

    /// Scrolls the open list `by` items, never past either end.
    pub fn scroll(&mut self, by: i32) {
        let last = self.items.len().saturating_sub(self.shown()) as i32;
        self.top = (self.top as i32 + by).clamp(0, last.max(0)) as usize;
    }
}

/// Where the open list goes for a combo at `r` in the form's `area`: under it, as wide, its items'
/// height; over it when it does not fit below but does above.
pub fn list_rect(r: Rect, c: &Combo, area: Rect) -> Rect {
    let h = c.shown() as i32 * ROW + 8;
    let below = Rect::new(r.x, r.bottom() + 4, r.w, h);
    if below.bottom() > area.bottom() && r.y - 4 - h >= area.y {
        Rect::new(r.x, r.y - 4 - h, r.w, h)
    } else {
        below
    }
}

/// The item at (x, y) in the open list at `l`, if any.
pub fn hit(l: Rect, c: &Combo, x: i32, y: i32) -> Option<usize> {
    if !l.contains(x, y) || y < l.y + 4 {
        return None;
    }
    let i = c.top + ((y - l.y - 4) / ROW) as usize;
    (i < c.items.len() && i < c.top + c.shown()).then_some(i)
}

/// What a key did to a combo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDid {
    /// Not the combo's key.
    Nothing,
    /// Taken: the lit item moved in the open list.
    Moved,
    /// The choice changed to this item (closed: ↑ ↓; open: Enter).
    Chose(usize),
}

/// A key for the combo: closed, ↑ ↓ Home End change the choice at once; open, they move the lit
/// item and Enter chooses it and closes the list.
pub fn key(c: &mut Combo, k: crate::EditKey) -> KeyDid {
    use crate::EditKey as K;
    if c.items.is_empty() {
        return if matches!(k, K::Up | K::Down | K::Home | K::End) { KeyDid::Moved } else { KeyDid::Nothing };
    }
    let last = c.items.len() - 1;
    let from = if c.open { c.lit } else { c.chosen };
    let to = match (k, from) {
        (K::Down, None) | (K::Up, None) | (K::Home, _) => 0,
        (K::Down, Some(i)) => (i + 1).min(last),
        (K::Up, Some(i)) => i.saturating_sub(1),
        (K::End, _) => last,
        (K::Enter, Some(i)) if c.open => {
            c.chosen = Some(i);
            c.close();
            return KeyDid::Chose(i);
        }
        _ => return KeyDid::Nothing,
    };
    if c.open {
        c.lit = Some(to);
        c.keep_in_view();
        KeyDid::Moved
    } else if c.chosen == Some(to) {
        KeyDid::Moved
    } else {
        c.chosen = Some(to);
        KeyDid::Chose(to)
    }
}

/// The closed combo in `r`: a capsule, the item chosen (else `hint`, quietly) and a small arrow on
/// the right, pointing up while the list is open.
pub fn draw(p: &mut dyn Painter, r: Rect, c: &Combo, focused: bool, hint: &str, swell: f32, t: &Theme) {
    crate::capsule(p, r, if focused || c.open { 0.25 } else { 0.0 }, swell);
    let size = 14.0;
    let room = (r.w - 44) as f32;
    let (words, ink) = match c.chosen_item() {
        Some(s) => (fit(p, s, size, false, room), t.text),
        None => (fit(p, hint, size, false, room), t.dim),
    };
    p.text(&words, size, r.x + 16, crate::baseline(r, size), ink, false);
    // the arrow: a small triangle, its rows one pixel each
    let (cx, cy) = (r.right() - 22, r.y + r.h / 2);
    for i in 0..4 {
        let w = 9 - 2 * i;
        let y = if c.open { cy + 1 - i } else { cy - 2 + i };
        p.fill(Rect::new(cx - w / 2, y, w, 1), crate::rgba(t.text.0, t.text.1, t.text.2, 220));
    }
}

/// The open list at `l`: glass, the items shown from `top`, the one chosen in the accent, the lit
/// one lighter, a thin bar when there are more than show.
pub fn draw_open(p: &mut dyn Painter, l: Rect, c: &Combo, t: &Theme) {
    // the menu's paper first, so the controls under the open list do not show through its glass
    let m = t.menu;
    p.round(l, 12.0, &mut |_, _, _| crate::rgba(m.0, m.1, m.2, 255));
    p.glass(l, 12.0, 0.7, 0.12);
    p.round(l, 12.0, &mut |_, _, d| if d > -1.2 { crate::rgba(150, 255, 200, 70) } else { 0 });
    let n = c.shown();
    let bar = c.items.len() > n;
    let w = if bar { l.w - 14 } else { l.w - 8 };
    for (i, item) in c.items.iter().enumerate().skip(c.top).take(n) {
        let y = l.y + 4 + (i - c.top) as i32 * ROW;
        let row = Rect::new(l.x + 4, y + 1, w, ROW - 2);
        let chosen = c.chosen == Some(i);
        if chosen {
            let a = t.accent;
            p.round(row, 8.0, &mut |_, _, _| crate::rgba(a.0, a.1, a.2, 90));
        } else if c.lit == Some(i) {
            p.round(row, 8.0, &mut |_, _, _| t.lit(70));
        }
        let s = fit(p, item, 14.0, false, (w - 24) as f32);
        p.text(&s, 14.0, row.x + 12, crate::baseline(row, 14.0), t.text, false);
    }
    if bar {
        let all = c.items.len() as f32;
        let track = Rect::new(l.right() - 7, l.y + 6, 3, l.h - 12);
        let th = ((track.h as f32 * n as f32 / all) as i32).max(16).min(track.h);
        let ty = track.y + ((track.h - th) as f32 * c.top as f32 / (all - n as f32).max(1.0)) as i32;
        p.round(Rect::new(track.x, ty, track.w, th), 1.5, &mut |_, _, _| t.lit(90));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditKey as K;

    fn sizes() -> Combo {
        Combo::new(["ตามจอ", "100%", "125%", "150%", "175%", "200%", "225%", "250%", "300%", "350%"].iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn closed_the_arrows_change_the_choice_at_once() {
        let mut c = sizes();
        assert_eq!(key(&mut c, K::Down), KeyDid::Chose(0));
        assert_eq!(key(&mut c, K::Down), KeyDid::Chose(1));
        assert_eq!(key(&mut c, K::End), KeyDid::Chose(9));
        assert_eq!(key(&mut c, K::Down), KeyDid::Moved, "at the end: still the combo's, no change");
        assert_eq!(key(&mut c, K::Home), KeyDid::Chose(0));
        assert_eq!(key(&mut c, K::Char('a')), KeyDid::Nothing);
        assert_eq!(key(&mut c, K::Enter), KeyDid::Nothing, "Enter on a closed combo is the program's");
    }

    #[test]
    fn open_the_arrows_light_an_item_and_enter_chooses_it() {
        let mut c = sizes();
        c.chosen = Some(5);
        c.open();
        assert_eq!((c.lit, c.top), (Some(5), 0), "the chosen item lit, in view");
        for _ in 0..4 {
            assert_eq!(key(&mut c, K::Down), KeyDid::Moved);
        }
        assert_eq!((c.lit, c.top, c.chosen), (Some(9), 2, Some(5)), "scrolled, the choice not yet changed");
        assert_eq!(key(&mut c, K::Enter), KeyDid::Chose(9));
        assert!(!c.open && c.chosen == Some(9));
    }

    #[test]
    fn the_list_opens_below_or_above_and_finds_its_items() {
        let mut c = sizes();
        let area = Rect::new(0, 0, 800, 600);
        let r = Rect::new(100, 100, 200, 36);
        let l = list_rect(r, &c, area);
        assert_eq!(l, Rect::new(100, 140, 200, 8 * ROW + 8), "below, eight items");
        let low = Rect::new(100, 540, 200, 36);
        assert!(list_rect(low, &c, area).bottom() <= low.y, "no room below: above");
        assert_eq!(hit(l, &c, 150, l.y + 4 + ROW + 3), Some(1));
        c.scroll(5);
        assert_eq!(c.top, 2, "never past the last");
        assert_eq!(hit(l, &c, 150, l.y + 4 + 3), Some(2));
        assert_eq!(hit(l, &c, 150, l.y + 1), None, "the list's rim");
        let few = Combo::new(vec!["a".into(), "b".into()]);
        assert_eq!(list_rect(r, &few, area).h, 2 * ROW + 8, "as tall as its items");
        assert_eq!(hit(list_rect(r, &few, area), &few, 150, 140 + 4 + 2 * ROW + 2), None);
    }
}
