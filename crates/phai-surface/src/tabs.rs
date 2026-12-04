//! A row of tabs as a web browser has them ([`crate::Kind::Tabs`]): each tab its icon, its words
//! and a close mark; the tab shown in the colour of the bar under it ([`BAR`], a panel of class
//! `bar`), its top corners rounded and its foot flaring into the bar, so the two read as one
//! piece; thin lines between the other tabs; a soft light under the pointer; a `+` after the last.
//! The tabs' words and which is shown are the program's ([`crate::Live::tabs`]).

use crate::{fit, rgba, Painter, Rect, Rgb, Theme};

/// The tabs of one row: their words, and which one is shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tabs {
    pub names: Vec<String>,
    pub shown: usize,
    /// Each tab's own picture (a web site's icon), 16 x 16 R G B A; empty: the control's icon.
    pub pictures: Vec<Vec<u8>>,
}

/// What a click on a row of tabs does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabHit {
    /// Show tab n.
    Show(usize),
    /// Close tab n (its close mark, or the middle button anywhere on it).
    Close(usize),
    /// A new tab (the `+`).
    New,
}

/// The colour of the tab shown and of the bar under the row (a panel of class `bar`).
pub const BAR: Rgb = (22, 52, 37);
/// Behind the tabs: darker than the bar.
pub const FRAME: Rgb = (6, 17, 12);

const GAP_TOP: i32 = 7;
const PLUS: i32 = 34;
const MIN_W: i32 = 64;
const MAX_W: i32 = 236;
const ROUND: f32 = 9.0;

/// Where each of `n` tabs is in the row `r`, and where the `+` is.
pub fn places(r: Rect, n: usize) -> (Vec<Rect>, Rect) {
    let n = n.max(1) as i32;
    let room = r.w - 12 - PLUS - 10;
    let w = (room / n).clamp(MIN_W, MAX_W);
    let (y, h) = (r.y + GAP_TOP, r.h - GAP_TOP);
    let tabs: Vec<Rect> = (0..n).map(|i| Rect::new(r.x + 12 + i * w, y, w, h)).collect();
    let last = tabs.last().copied().unwrap_or(Rect::new(r.x + 12, y, 0, h));
    let plus = Rect::new(last.right() + 6, y + (h - 28) / 2 - 1, 28, 28);
    (tabs, plus)
}

/// The close mark of a tab at `t`.
pub fn close_rect(t: Rect) -> Rect {
    Rect::new(t.right() - 28, t.y + (t.h - 20) / 2, 20, 20)
}

/// What is at (x, y) in a row `r` of `n` tabs (the close marks only when there are two or more);
/// `middle`: the middle button, which closes the tab it is on.
pub fn hit(r: Rect, n: usize, x: i32, y: i32, middle: bool) -> Option<TabHit> {
    let (tabs, plus) = places(r, n);
    if plus.contains(x, y) {
        return (!middle).then_some(TabHit::New);
    }
    let i = tabs.iter().position(|t| t.contains(x, y))?;
    if middle || (n > 1 && close_rect(tabs[i]).contains(x, y)) {
        return (n > 1).then_some(TabHit::Close(i));
    }
    Some(TabHit::Show(i))
}

/// The springs' names for a row's parts: tab n, its close mark, the `+`.
pub fn part_key(control: &str, part: TabHit) -> String {
    match part {
        TabHit::Show(i) => format!("{control}#{i}"),
        TabHit::Close(i) => format!("{control}#{i}x"),
        TabHit::New => format!("{control}#new"),
    }
}

fn color(c: Rgb, a: u8) -> u32 {
    rgba(c.0, c.1, c.2, a)
}

/// The two flares at the foot of the tab shown: the bar's colour curving out into the frame.
fn flares(p: &mut dyn Painter, t: Rect, bar: Rgb) {
    let r = ROUND as i32;
    let foot = t.bottom();
    for (cx, dir) in [(t.x - r, -1), (t.right() + r, 1)] {
        // a square of the bar's colour beside the foot, less a quarter circle around (cx, foot - r)
        for dy in 0..r {
            for dx in 0..r {
                let (px, py) = (if dir < 0 { cx + dx } else { cx - dx - 1 }, foot - r + dy);
                let fx = px as f32 + 0.5 - cx as f32;
                let fy = py as f32 + 0.5 - (foot - r) as f32;
                let d = (fx * fx + fy * fy).sqrt();
                let a = (d - ROUND + 0.5).clamp(0.0, 1.0);
                if a > 0.0 {
                    p.fill(Rect::new(px, py, 1, 1), color(bar, (a * 255.0) as u8));
                }
            }
        }
    }
}

/// Draws a row of tabs in `r`; `swell(part)` is how lit each part is under the pointer (0 to 1).
pub fn draw(p: &mut dyn Painter, r: Rect, tabs: &Tabs, icon: &str, swell: &dyn Fn(TabHit) -> f32) {
    draw_in(p, r, tabs, icon, swell, &Theme::PHAI)
}

/// The same in theme `th`'s colours. The tabs' words are never bold, the shown one's included,
/// as a web browser's are (the owner, 2026-12-04: "toolbar ไม่เอา bold").
pub fn draw_in(p: &mut dyn Painter, r: Rect, tabs: &Tabs, icon: &str, swell: &dyn Fn(TabHit) -> f32, th: &Theme) {
    p.fill(r, color(th.frame, 255));
    let n = tabs.names.len().max(1);
    let (places, plus) = places(r, n);
    let shown = tabs.shown.min(n - 1);
    for (i, t) in places.iter().copied().enumerate() {
        let on = i == shown;
        if on {
            // the tab shown: the bar's colour, the top corners round, the foot open into the bar
            p.round(Rect::new(t.x, t.y, t.w, t.h + ROUND as i32 + 2), ROUND, &mut |_, _, _| color(th.bar, 255));
            p.fill(Rect::new(t.x, t.y + t.h - 1, t.w, 1), color(th.bar, 255));
            flares(p, t, th.bar);
        } else {
            let k = swell(TabHit::Show(i));
            if k > 0.01 {
                p.round(Rect::new(t.x + 3, t.y + 2, t.w - 6, t.h - 7), 8.0, &mut |_, _, _| th.lit((26.0 * k.min(1.2)) as u8));
            }
            // a thin line after it, unless the next one is the tab shown (or it is the last)
            if i + 1 < n && i + 1 != shown {
                p.fill(Rect::new(t.right(), t.y + 9, 1, t.h - 18), th.lit(45));
            }
        }
        let text_color = if on { th.text } else { th.dim };
        let close = n > 1;
        let own = tabs.pictures.get(i).filter(|px| px.len() == 16 * 16 * 4);
        if let (Some(px), true) = (own, t.w >= 60) {
            p.image(px, 16, 16, Rect::new(t.x + 12, t.y + (t.h - 16) / 2 - 1, 16, 16));
        } else if !icon.is_empty() && t.w >= 60 {
            p.icon(&format!("{icon}-16"), t.x + 12, t.y + (t.h - 16) / 2 - 1, if on { th.accent } else { th.dim });
        }
        let left = if icon.is_empty() || t.w < 60 { t.x + 12 } else { t.x + 36 };
        let room = t.right() - (if close { 32 } else { 10 }) - left;
        let words = tabs.names.get(i).map(String::as_str).unwrap_or("");
        let size = 13.0;
        let s = fit(p, words, size, false, room as f32);
        p.text(&s, size, left, t.y + (t.h as f32 / 2.0 + size * 0.42 - 1.0).round() as i32, text_color, false);
        if close {
            let c = close_rect(t);
            let k = swell(TabHit::Close(i));
            if k > 0.01 {
                p.round(c, 10.0, &mut |_, _, _| th.lit((40.0 * k.min(1.2)) as u8));
            }
            p.icon("close-16", c.x + 2, c.y + 2, if on || k > 0.3 { th.text } else { th.dim });
        }
    }
    let k = swell(TabHit::New);
    // the + bare until the pointer is on it, as the toolbar's flat buttons
    if k > 0.01 {
        p.round(plus, 14.0, &mut |_, _, _| th.lit((34.0 * k.min(1.2)) as u8));
    }
    p.icon("add-16", plus.x + 6, plus.y + 6, th.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_share_the_row_as_a_browser_s_do() {
        let r = Rect::new(0, 0, 1100, 42);
        let (t, plus) = places(r, 2);
        assert_eq!((t[0].w, t[1].x), (236, 248), "few tabs: each at its widest");
        assert_eq!(plus.x, t[1].right() + 6, "the + right after the last tab");
        let (t, _) = places(r, 30);
        assert_eq!(t[0].w, 64, "many tabs: each at its narrowest");
        // a click on a tab shows it; on its close mark closes it; the + opens a new one
        let (t, plus) = places(r, 3);
        assert_eq!(hit(r, 3, t[1].x + 40, 25, false), Some(TabHit::Show(1)));
        let c = close_rect(t[2]);
        assert_eq!(hit(r, 3, c.x + 10, c.y + 10, false), Some(TabHit::Close(2)));
        assert_eq!(hit(r, 3, plus.x + 10, plus.y + 10, false), Some(TabHit::New));
        assert_eq!(hit(r, 3, t[0].x + 40, 25, true), Some(TabHit::Close(0)), "the middle button closes");
        // one tab alone has no close mark
        let (t, _) = places(r, 1);
        let c = close_rect(t[0]);
        assert_eq!(hit(r, 1, c.x + 10, c.y + 10, false), Some(TabHit::Show(0)));
        assert_eq!(hit(r, 3, 1090, 25, false), None, "past the + is nothing");
        assert_eq!(part_key("Browser.tabs", TabHit::Close(2)), "Browser.tabs#2x");
    }
}
