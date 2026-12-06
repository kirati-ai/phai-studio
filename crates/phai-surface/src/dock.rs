//! A dock as a Mac's (phai-os's request 7; made by hand in phai-display's shell first; the owner:
//! "icon ตรง task bar มันใหญ่ไปมาก ขอสมดุลหน่อย"): a glass bar of tiles in the middle of its place,
//! the programs, then a thin line and the windows open. The tile under the pointer swells to 1.5
//! times, its neighbours 1.3 and 1.1, the row parting to make room and the glass widening with
//! them; a dot under a program with windows open (bright for the one in front), and its name over
//! the tile the pointer is on. A panel of class `dock` in a Phai form ([`crate::Live::docks`]).
//! The swelling follows the springs `<form>.<id>#dock<i>` ([`crate::Form::hover_keys`]).

use crate::{fit, rgba, Painter, Picture, Rect, Theme};

/// The dock's height.
pub const H: i32 = 58;
/// A tile's place at rest.
pub const TILE: i32 = 44;
/// An icon's size at rest.
pub const ICON: i32 = 34;
const GAP: i32 = 6;
const LINE: i32 = 14;

/// One tile: what a click sends (`id`), its name, its picture or Phai's icon, its windows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item {
    pub id: String,
    pub words: String,
    pub icon: String,
    pub picture: Option<Picture>,
    /// It has windows open: a dot under it.
    pub open: bool,
    /// One of them is in front: the dot bright.
    pub front: bool,
}

impl Item {
    pub fn new(id: impl Into<String>, words: impl Into<String>) -> Item {
        Item { id: id.into(), words: words.into(), ..Item::default() }
    }
    pub fn icon(mut self, name: impl Into<String>) -> Item {
        self.icon = name.into();
        self
    }
    pub fn picture(mut self, w: usize, h: usize, rgba: impl Into<std::sync::Arc<[u8]>>) -> Item {
        self.picture = Some(Picture::new(w, h, rgba));
        self
    }
    pub fn open(mut self, front: bool) -> Item {
        self.open = true;
        self.front = front;
        self
    }
}

/// A dock's tiles: the first `programs` are the programs, the rest the windows open (after a line).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dock {
    pub items: Vec<Item>,
    pub programs: usize,
}

/// Where the dock and its tiles are at rest in its place `r`: in the middle, at the bottom, as
/// many tiles as fit.
pub fn places(r: Rect, d: &Dock) -> (Rect, Vec<Rect>) {
    let fit = ((r.w - 16 - LINE + GAP) / (TILE + GAP)).max(0) as usize;
    let n = d.items.len().min(fit);
    let programs = d.programs.min(n);
    let line = if n > programs && programs > 0 { LINE } else { 0 };
    let total = 16 + n as i32 * TILE + (n as i32 - 1).max(0) * GAP + line;
    let bar = Rect::new(r.x + (r.w - total) / 2, r.bottom() - H, total, H);
    let y = bar.y + (H - TILE) / 2;
    let tiles = (0..n)
        .map(|i| {
            let after = if i >= programs { line } else { 0 };
            Rect::new(bar.x + 8 + i as i32 * (TILE + GAP) + after, y, TILE, TILE)
        })
        .collect();
    (bar, tiles)
}

/// How swollen each of `n` tiles is from the springs `at(i)` under the pointer: its own, 0.57 of its
/// neighbours' and 0.21 of the next ones' (1.5, 1.3 and 1.1 times at full).
pub fn balanced(n: usize, at: &dyn Fn(usize) -> f32) -> Vec<f32> {
    let a = |j: isize| if j >= 0 && (j as usize) < n { at(j as usize) } else { 0.0 };
    (0..n as isize).map(|i| a(i) + 0.57 * (a(i - 1) + a(i + 1)) + 0.21 * (a(i - 2) + a(i + 2))).collect()
}

/// An icon's size for swelling `k`.
pub fn icon_size(k: f32) -> i32 {
    (ICON as f32 * (1.0 + 0.5 * k)).round() as i32
}

/// The tile at (x, y), if any (its place at rest).
pub fn hit(r: Rect, d: &Dock, x: i32, y: i32) -> Option<usize> {
    places(r, d).1.iter().position(|t| t.contains(x, y))
}

/// Draws the dock in `r`; `lit(i)` is tile i's spring.
pub fn draw(p: &mut dyn Painter, r: Rect, d: &Dock, t: &Theme, lit: &dyn Fn(usize) -> f32) {
    let (bar, tiles) = places(r, d);
    let n = tiles.len();
    if n == 0 {
        return;
    }
    let ks = balanced(n, lit);
    let extra: Vec<i32> = ks.iter().map(|k| icon_size(*k) - ICON).collect();
    let grow: i32 = extra.iter().sum();
    let glass = Rect::new(bar.x - grow / 2, bar.y, bar.w + grow, bar.h);
    p.glass(glass, 18.0, 0.36, 0.2);
    let programs = d.programs.min(n);
    if programs > 0 && n > programs {
        let x = tiles[programs].x - 10 + (extra[..programs].iter().sum::<i32>() - extra[programs..].iter().sum::<i32>()) / 2;
        p.fill(Rect::new(x, bar.y + 12, 1, H - 24), t.lit(60));
    }
    let mut label: Option<(usize, f32)> = None;
    for (i, (it, tr)) in d.items.iter().zip(&tiles).enumerate() {
        let (k, px) = (ks[i], icon_size(ks[i]));
        let shift = (extra[..i].iter().sum::<i32>() - extra[i + 1..].iter().sum::<i32>()) / 2;
        let lift = (k.min(1.2) * 6.0) as i32;
        let place = Rect::new(tr.x + (tr.w - px) / 2 + shift, tr.y + 4 - (px - ICON) - lift, px, px);
        if let Some(pic) = &it.picture {
            p.image(&pic.rgba, pic.w, pic.h, crate::list::fit_in(pic.w, pic.h, place));
        } else if !it.icon.is_empty() {
            let over = lit(i) > 0.5;
            p.icon_sized(&it.icon, place, if over { t.accent } else { t.text });
        }
        if it.open {
            let c = if it.front { rgba(t.accent.0, t.accent.1, t.accent.2, 255) } else { rgba(t.dim.0, t.dim.1, t.dim.2, 160) };
            p.round(Rect::new(tr.x + tr.w / 2 - 2 + shift, bar.bottom() - 6, 4, 4), 2.0, &mut |_, _, _| c);
        }
        let own = lit(i);
        if own > 0.5 && label.is_none_or(|(_, l)| own > l) {
            label = Some((i, own));
        }
    }
    // the name of the tile the pointer is on, over it
    if let Some((i, _)) = label {
        let s = fit(p, &d.items[i].words, 12.0, false, 260.0);
        let tw = p.width(&s, 12.0, false) as i32;
        let tr = tiles[i];
        let shift = (extra[..i].iter().sum::<i32>() - extra[i + 1..].iter().sum::<i32>()) / 2;
        let pill = Rect::new(tr.x + tr.w / 2 + shift - tw / 2 - 10, bar.y - 30, tw + 20, 22);
        p.glass(pill, 11.0, 0.55, 0.2);
        p.text(&s, 12.0, pill.x + 10, pill.y + 15, t.text, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dock(programs: usize, wins: usize) -> Dock {
        let mut items: Vec<Item> = (0..programs).map(|i| Item::new(format!("p{i}"), format!("โปรแกรม {i}")).icon("app")).collect();
        items.extend((0..wins).map(|i| Item::new(format!("w{i}"), format!("หน้าต่าง {i}")).open(i == 0)));
        Dock { items, programs }
    }

    #[test]
    fn the_dock_sits_in_the_middle_and_parts_its_windows() {
        let r = Rect::new(0, 0, 1280, 800);
        let (bar, tiles) = places(r, &dock(7, 2));
        assert_eq!(bar.x + bar.w / 2, 640, "in the middle");
        assert_eq!(bar.bottom(), 800);
        assert_eq!(tiles[7].x - tiles[6].right(), GAP + LINE, "a line before the windows");
        assert_eq!(hit(r, &dock(7, 2), tiles[3].x + 5, tiles[3].y + 5), Some(3));
        // more than fit: the dock stays inside
        let (bar, tiles) = places(Rect::new(0, 0, 600, 100), &dock(7, 30));
        assert!(bar.x >= 0 && bar.right() <= 600 && tiles.len() < 37);
    }

    #[test]
    fn it_swells_as_a_mac_s_does() {
        let ks = balanced(7, &|i| if i == 3 { 1.0 } else { 0.0 });
        let sizes: Vec<f32> = ks.iter().map(|k| icon_size(*k) as f32 / ICON as f32).collect();
        assert!((sizes[3] - 1.5).abs() < 0.02, "1.5 under the pointer: {sizes:?}");
        assert!((sizes[2] - 1.3).abs() < 0.03 && (sizes[4] - 1.3).abs() < 0.03, "1.3 beside it");
        assert!((sizes[1] - 1.1).abs() < 0.03 && (sizes[5] - 1.1).abs() < 0.03, "1.1 next");
        assert_eq!(sizes[0], 1.0);
    }
}
