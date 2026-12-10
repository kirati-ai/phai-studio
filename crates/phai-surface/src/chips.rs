//! A row of small buttons the program fills (a panel of class `chips`): a web browser's bookmarks
//! bar, a list of recent files. Each chip its picture (a site's icon) or Phai's icon, and its
//! words; flat, lit under the pointer; a click tells the program which (phai-app's
//! `Program::chip`), the middle button too (open it in a new tab). What does not fit is left out
//! on the right, as Chrome's bar leaves it.

use crate::{fit, Painter, Rect, Theme};

/// One chip: what a click on it sends, its words, its picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Chip {
    pub id: String,
    pub words: String,
    /// 16 x 16 R G B A (a site's icon); empty: `icon`.
    pub picture: Vec<u8>,
    /// Phai's icon name when it has no picture (`web`, `bookmark`); empty: none.
    pub icon: String,
}

const H: i32 = 26;
const MAX_W: i32 = 180;

/// Where each chip is in the row `r` (those that fit), as wide as its words, at most 180.
pub fn places(p: &mut dyn Painter, r: Rect, chips: &[Chip]) -> Vec<Rect> {
    let mut x = r.x + 6;
    let y = r.y + (r.h - H) / 2;
    let mut out = Vec::new();
    for c in chips {
        let has_pic = !c.picture.is_empty() || !c.icon.is_empty();
        // 8 before, the picture's 16 and 6 after it, the words, 8 after (as draw puts them): every
        // name with a picture was 4 pixels short and cut (Phai Browser's bar, 2026-12-10)
        let w = ((p.width(&c.words, 12.0, false).ceil() as i32) + if has_pic { 38 } else { 16 }).min(MAX_W);
        if x + w > r.right() - 4 {
            break;
        }
        out.push(Rect::new(x, y, w, H));
        x += w + 2;
    }
    out
}

/// The chip at (x, y) in the row `r`, if any.
pub fn hit(p: &mut dyn Painter, r: Rect, chips: &[Chip], x: i32, y: i32) -> Option<usize> {
    places(p, r, chips).iter().position(|c| c.contains(x, y))
}

/// Draws the row; `lit(i)` how lit chip i is under the pointer.
pub fn draw(p: &mut dyn Painter, r: Rect, chips: &[Chip], t: &Theme, lit: &dyn Fn(usize) -> f32) {
    for (i, (c, cr)) in chips.iter().zip(places(p, r, chips)).enumerate() {
        let k = lit(i);
        if k > 0.01 {
            p.round(cr, cr.h as f32 / 2.0, &mut |_, _, _| t.lit((30.0 * k.min(1.2)) as u8));
        }
        let mut x = cr.x + 8;
        if c.picture.len() == 16 * 16 * 4 {
            p.image(&c.picture, 16, 16, Rect::new(x, cr.y + (cr.h - 16) / 2, 16, 16));
            x += 22;
        } else if !c.icon.is_empty() {
            p.icon(&format!("{}-16", c.icon), x, cr.y + (cr.h - 16) / 2, t.dim);
            x += 22;
        }
        let s = fit(p, &c.words, 12.0, false, (cr.right() - 8 - x) as f32);
        p.text(&s, 12.0, x, cr.y + (cr.h as f32 / 2.0 + 12.0 * 0.42).round() as i32, t.text, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mono;
    impl Painter for Mono {
        fn fill(&mut self, _: Rect, _: u32) {}
        fn round(&mut self, _: Rect, _: f32, _: &mut dyn FnMut(i32, i32, f32) -> u32) {}
        fn glass(&mut self, _: Rect, _: f32, _: f32, _: f32) {}
        fn text(&mut self, s: &str, size: f32, _: i32, _: i32, _: (u8, u8, u8), b: bool) -> f32 {
            self.width(s, size, b)
        }
        fn width(&mut self, s: &str, _: f32, _: bool) -> f32 {
            s.chars().count() as f32 * 7.0
        }
        fn icon(&mut self, _: &str, _: i32, _: i32, _: (u8, u8, u8)) {}
    }

    #[test]
    fn chips_fill_the_row_and_what_does_not_fit_is_left_out() {
        let mut p = Mono;
        let chip = |id: &str, w: &str| Chip { id: id.into(), words: w.into(), icon: "web".into(), ..Chip::default() };
        let chips: Vec<Chip> = (0..20).map(|i| chip(&format!("b{i}"), "วิกิพีเดีย")).collect();
        let r = Rect::new(0, 100, 400, 30);
        let at = places(&mut p, r, &chips);
        assert!(at.len() < 20 && !at.is_empty(), "only those that fit: {}", at.len());
        assert!(at.last().unwrap().right() <= 396);
        assert_eq!(at[0].w, 10 * 7 + 38, "as wide as its words and icon");
        // the words get all the room they were measured at: never cut when they fit
        assert_eq!(fit(&mut p, "วิกิพีเดีย", 12.0, false, (at[0].right() - 8 - (at[0].x + 8 + 22)) as f32), "วิกิพีเดีย");
        assert_eq!(hit(&mut p, r, &chips, at[1].x + 5, at[1].y + 5), Some(1));
        assert_eq!(hit(&mut p, r, &chips, 399, 115), None);
        let long = vec![chip("x", &"ก".repeat(80))];
        assert_eq!(places(&mut p, r, &long)[0].w, 180, "a long name cut at 180");
    }
}
