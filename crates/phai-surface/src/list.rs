//! A list to choose from (a `.phf` `list` or `listbox` in a Phai form): rows one under another,
//! each its picture (from the program: a program's icon) or Phai's icon, its words and a quieter
//! second line. A click or ↑ ↓ Home End chooses a row, lit in the accent; a list longer than its
//! place scrolls (the wheel, or the keys keep the row chosen in view) with a thin bar on the right.
//! The rows are the program's ([`crate::Live::lists`]); which one is chosen is there too.
//!
//! Asked by phai-os (docs/requests.md, ว1): the Windows programs' page of the program centre drew
//! its rows and took their clicks itself because a form could not.
//!
//! Class `compact` (phai-os's request 10, as Windows' Installed apps): thin rows with 24 px
//! pictures; any list's rows may have cells on the right (a version, a date, a size: each column
//! as wide as its widest, its words to the right) and a "…" at the end that opens the row's menu
//! ([`Row::menu`]; the program learns the choice with [`crate::Live::row_choice`]).

use crate::{fit, Painter, Picture, Rect, Theme};

/// One row: what it is to the program (`id`), its words, its second line, its picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub words: String,
    /// A second, quieter line under the words; empty: none.
    pub more: String,
    /// Phai's icon name when it has no picture; empty: none.
    pub icon: String,
    /// A picture from the program (a program's own icon), drawn in the row's 36 px square (24 in a
    /// compact list).
    pub picture: Option<Picture>,
    /// Cells on the right of the row, quieter: a version, a date, a size.
    pub cells: Vec<String>,
    /// The words of the row's menu, opened by the "…" at its end; none: no "…".
    pub menu: Vec<String>,
}

impl Row {
    pub fn new(id: impl Into<String>, words: impl Into<String>) -> Row {
        Row { id: id.into(), words: words.into(), ..Row::default() }
    }
    /// With a second line.
    pub fn more(mut self, s: impl Into<String>) -> Row {
        self.more = s.into();
        self
    }
    /// With Phai's icon `name`.
    pub fn icon(mut self, name: impl Into<String>) -> Row {
        self.icon = name.into();
        self
    }
    /// With cells on its right (a version, a date, a size).
    pub fn cells<S: Into<String>>(mut self, cells: impl IntoIterator<Item = S>) -> Row {
        self.cells = cells.into_iter().map(Into::into).collect();
        self
    }
    /// With a menu opened by the "…" at its end (`["เปลี่ยนชื่อ", "ถอนโปรแกรม"]`).
    pub fn menu<S: Into<String>>(mut self, words: impl IntoIterator<Item = S>) -> Row {
        self.menu = words.into_iter().map(Into::into).collect();
        self
    }
    /// With a picture (`w` x `h`, R G B A each).
    pub fn picture(mut self, w: usize, h: usize, rgba: impl Into<std::sync::Arc<[u8]>>) -> Row {
        self.picture = Some(Picture::new(w, h, rgba));
        self
    }
}

/// A list's rows, the one chosen and the first shown.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct List {
    pub rows: Vec<Row>,
    pub chosen: Option<usize>,
    /// The first row shown.
    pub top: usize,
    /// Thin rows (the list's class `compact`; the form keeps it so).
    pub compact: bool,
}

/// A row's height: 56 when some row has a second line, else 36; in a compact list 44 and 32.
pub fn row_height(l: &List) -> i32 {
    match (l.rows.iter().any(|r| !r.more.is_empty()), l.compact) {
        (true, false) => 56,
        (false, false) => 36,
        (true, true) => 44,
        (false, true) => 32,
    }
}

/// The width of the "…" at a row's end.
pub const MORE_W: i32 = 32;

/// Where a click lands in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListHit {
    /// On row `i`.
    Row(usize),
    /// On row `i`'s "…" (it has a menu).
    More(usize),
}

/// The "…" of a row at `y` (its top) in a list whose rows are `w` wide from `x`.
pub fn more_rect(x: i32, w: i32, y: i32, h: i32) -> Rect {
    Rect::new(x + w - MORE_W - 4, y + (h - 28) / 2, MORE_W, 28)
}

/// How many whole rows the place `r` shows.
pub fn rows_fit(r: Rect, l: &List) -> usize {
    (r.h / row_height(l)).max(1) as usize
}

impl List {
    pub fn new(rows: Vec<Row>) -> List {
        List { rows, chosen: None, top: 0, compact: false }
    }

    /// The row chosen, if any.
    pub fn chosen_row(&self) -> Option<&Row> {
        self.rows.get(self.chosen?)
    }

    /// Scrolls so the row chosen is in view in a place showing `fit` rows.
    pub fn keep_in_view(&mut self, fit: usize) {
        let fit = fit.max(1);
        if let Some(c) = self.chosen {
            if c < self.top {
                self.top = c;
            } else if c >= self.top + fit {
                self.top = c + 1 - fit;
            }
        }
        self.top = self.top.min(self.rows.len().saturating_sub(fit));
    }

    /// Scrolls `by` rows (down when positive), never past either end.
    pub fn scroll(&mut self, by: i32, fit: usize) {
        let last = self.rows.len().saturating_sub(fit.max(1)) as i32;
        self.top = (self.top as i32 + by).clamp(0, last.max(0)) as usize;
    }
}

/// The row at (x, y) in the list's place `r`, if any.
pub fn hit(r: Rect, l: &List, x: i32, y: i32) -> Option<usize> {
    if !r.contains(x, y) {
        return None;
    }
    let i = l.top + ((y - r.y) / row_height(l)) as usize;
    (i < l.rows.len()).then_some(i)
}

/// Where (x, y) lands in the list's place `r`: a row, or a row's "…".
pub fn hit_part(r: Rect, l: &List, x: i32, y: i32) -> Option<ListHit> {
    let i = hit(r, l, x, y)?;
    let h = row_height(l);
    let w = if l.rows.len() > rows_fit(r, l) { r.w - 8 } else { r.w };
    let y0 = r.y + (i - l.top) as i32 * h;
    Some(if !l.rows[i].menu.is_empty() && more_rect(r.x, w, y0, h).contains(x, y) { ListHit::More(i) } else { ListHit::Row(i) })
}

/// The id a row's menu item `k` has in [`crate::Menu`]: the list's id, the row's id and `k`,
/// apart with a character no words hold (read back with [`crate::Live::row_choice`]).
pub fn menu_id(list: &str, row: &str, k: usize) -> String {
    format!("\u{1f}{list}\u{1f}{row}\u{1f}{k}")
}

/// A row-menu item's id read back: the list's id, the row's id, the item's place.
pub fn parse_menu_id(id: &str) -> Option<(&str, &str, usize)> {
    let mut it = id.strip_prefix('\u{1f}')?.split('\u{1f}');
    let (list, row, k) = (it.next()?, it.next()?, it.next()?.parse().ok()?);
    it.next().is_none().then_some((list, row, k))
}

/// A key for the list: ↑ ↓ Home End PageUp-like moves choose a row. True when the key is the
/// list's (even when the choice stays, at an end); the program learns the choice from `chosen`.
pub fn key(l: &mut List, k: crate::EditKey, fit: usize) -> bool {
    use crate::EditKey as K;
    if l.rows.is_empty() {
        return matches!(k, K::Up | K::Down | K::Home | K::End);
    }
    let last = l.rows.len() - 1;
    l.chosen = Some(match (k, l.chosen) {
        (K::Down, None) | (K::Up, None) | (K::Home, _) => 0,
        (K::Down, Some(i)) => (i + 1).min(last),
        (K::Up, Some(i)) => i.saturating_sub(1),
        (K::End, _) => last,
        _ => return false,
    });
    l.keep_in_view(fit);
    true
}

/// Where a picture `w` x `h` goes in `r`: as large as fits, its shape kept, in the middle.
pub fn fit_in(w: usize, h: usize, r: Rect) -> Rect {
    if w == 0 || h == 0 || r.w <= 0 || r.h <= 0 {
        return Rect::new(r.x, r.y, 0, 0);
    }
    let k = (r.w as f32 / w as f32).min(r.h as f32 / h as f32);
    let (dw, dh) = (((w as f32 * k).round() as i32).max(1), ((h as f32 * k).round() as i32).max(1));
    Rect::new(r.x + (r.w - dw) / 2, r.y + (r.h - dh) / 2, dw, dh)
}

/// Draws the list in `r`: the rows that fit from `top`, the one chosen lit (stronger while the
/// list has the keyboard), and a thin bar when there are more rows than fit. With no rows, `empty`
/// (the control's words: what to say when there is nothing) quietly.
pub fn draw(p: &mut dyn Painter, r: Rect, l: &List, focused: bool, empty: &str, t: &Theme) {
    if l.rows.is_empty() {
        if !empty.is_empty() {
            let s = fit(p, empty, 14.0, false, r.w as f32);
            p.text(&s, 14.0, r.x + 4, r.y + 24, t.dim, false);
        }
        return;
    }
    let h = row_height(l);
    let two = l.rows.iter().any(|r| !r.more.is_empty());
    let compact = l.compact;
    let fit_n = rows_fit(r, l);
    let bar = l.rows.len() > fit_n;
    let w = if bar { r.w - 8 } else { r.w };
    // the cells' columns, from the right: each as wide as its widest among the rows shown, after
    // the "…" when any row has a menu
    const CELL: f32 = 12.0;
    let shown = || l.rows.iter().skip(l.top).take(fit_n);
    let columns = shown().map(|r| r.cells.len()).max().unwrap_or(0);
    let mut widths = vec![0i32; columns];
    for row in shown() {
        for (k, c) in row.cells.iter().enumerate() {
            widths[k] = widths[k].max(p.width(c, CELL, false).ceil() as i32);
        }
    }
    let more = shown().any(|r| !r.menu.is_empty());
    let mut right = r.x + w - 8 - if more { MORE_W + 4 } else { 0 };
    let mut col_right = vec![0i32; columns];
    for k in (0..columns).rev() {
        col_right[k] = right;
        right -= widths[k] + 20;
    }
    let words_end = if columns > 0 { right + 12 } else { right };
    for (i, row) in l.rows.iter().enumerate().skip(l.top).take(fit_n) {
        let y = r.y + (i - l.top) as i32 * h;
        let on = l.chosen == Some(i);
        if on {
            let a = t.accent;
            p.round(Rect::new(r.x, y + 2, w, h - 4), 10.0, &mut |_, _, _| crate::rgba(a.0, a.1, a.2, if focused { 80 } else { 50 }));
        }
        let (side, inset) = if compact { (24, 10) } else if two { (36, 10) } else { (20, 8) };
        let square = Rect::new(r.x + 8, y + (h - side) / 2, side, side);
        let mut x = r.x + 8;
        if let Some(pic) = &row.picture {
            p.image(&pic.rgba, pic.w, pic.h, fit_in(pic.w, pic.h, square));
            x += side + inset;
        } else if !row.icon.is_empty() {
            if compact {
                p.icon(&row.icon, square.x, square.y, if on { t.accent } else { t.text });
            } else if two {
                p.icon(&row.icon, square.x + 6, square.y + 6, if on { t.accent } else { t.text });
            } else {
                p.icon(&format!("{}-16", row.icon), square.x + 2, square.y + 2, if on { t.accent } else { t.text });
            }
            x += side + inset;
        }
        let room = (words_end - x) as f32;
        // the row chosen shows by its light, its words plain (the owner: "font ก้ไม่ต้องเอา bold ด้วย")
        let size = if two && !compact { 15.0 } else { 14.0 };
        let words = fit(p, &row.words, size, false, room);
        if two {
            let (wb, mb) = if compact { (y + 19, y + 35) } else { (y + 26, y + 45) };
            p.text(&words, size, x, wb, t.text, false);
            let more = fit(p, &row.more, 12.0, false, room);
            p.text(&more, 12.0, x, mb, t.dim, false);
        } else {
            p.text(&words, 14.0, x, y + (h as f32 / 2.0 + 14.0 * 0.42).round() as i32, t.text, false);
        }
        // its cells, each to the right of its column
        for (k, c) in row.cells.iter().enumerate() {
            let cw = p.width(c, CELL, false) as i32;
            p.text(c, CELL, col_right[k] - cw, y + (h as f32 / 2.0 + CELL * 0.42).round() as i32, t.dim, false);
        }
        // its "…": three dots
        if !row.menu.is_empty() {
            let m = more_rect(r.x, w, y, h);
            for d in 0..3 {
                let dot = Rect::new(m.x + m.w / 2 - 8 + d * 7, m.y + m.h / 2 - 1, 3, 3);
                p.round(dot, 1.5, &mut |_, _, _| crate::rgba(t.dim.0, t.dim.1, t.dim.2, 255));
            }
        }
    }
    if bar {
        // the thin bar: where the rows shown are among all of them
        let n = l.rows.len() as f32;
        let track = Rect::new(r.right() - 4, r.y + 2, 3, r.h - 4);
        let th = ((track.h as f32 * fit_n as f32 / n) as i32).max(16).min(track.h);
        let ty = track.y + ((track.h - th) as f32 * l.top as f32 / (n - fit_n as f32).max(1.0)) as i32;
        p.round(Rect::new(track.x, ty, track.w, th), 1.5, &mut |_, _, _| t.lit(90));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EditKey;

    fn rows(n: usize) -> List {
        List::new((0..n).map(|i| Row::new(format!("r{i}"), format!("โปรแกรม {i}")).more("โปรแกรมของ Windows")).collect())
    }

    #[test]
    fn keys_choose_and_keep_the_row_in_view() {
        let mut l = rows(10);
        assert!(key(&mut l, EditKey::Down, 3));
        assert_eq!(l.chosen, Some(0), "the first ↓ chooses the first row");
        for _ in 0..4 {
            key(&mut l, EditKey::Down, 3);
        }
        assert_eq!((l.chosen, l.top), (Some(4), 2), "the fifth row, scrolled so it is the last shown");
        key(&mut l, EditKey::End, 3);
        assert_eq!((l.chosen, l.top), (Some(9), 7));
        assert!(key(&mut l, EditKey::Down, 3), "at the end ↓ is still the list's");
        assert_eq!(l.chosen, Some(9));
        key(&mut l, EditKey::Home, 3);
        assert_eq!((l.chosen, l.top), (Some(0), 0));
        assert!(!key(&mut l, EditKey::Char('a'), 3), "letters are not the list's");
        assert!(!key(&mut l, EditKey::Enter, 3), "Enter is the program's");
    }

    #[test]
    fn a_click_finds_its_row_and_the_wheel_scrolls() {
        let mut l = rows(10);
        let r = Rect::new(10, 100, 300, 56 * 3 + 20);
        assert_eq!(rows_fit(r, &l), 3);
        assert_eq!(hit(r, &l, 50, 100 + 56 + 3), Some(1));
        l.scroll(2, 3);
        assert_eq!(hit(r, &l, 50, 100 + 56 + 3), Some(3), "scrolled two rows");
        l.scroll(100, 3);
        assert_eq!(l.top, 7, "never past the last");
        l.scroll(-100, 3);
        assert_eq!(l.top, 0);
        let short = List::new(vec![Row::new("a", "หนึ่ง")]);
        assert_eq!(row_height(&short), 36, "no second lines: shorter rows");
        assert_eq!(hit(r, &short, 50, 100 + 40), None, "under the last row: nothing");
    }

    /// A compact list as Windows' Installed apps (phai-os's request 10): thin rows, cells on the
    /// right in columns, the "…" found by a click, its menu's ids read back.
    #[test]
    fn a_compact_list_with_cells_and_a_menu() {
        let mut l = List::new(vec![
            Row::new("a", "ไผ่").more("Monrak Net").cells(["1.0", "6/12/2569", "12 MB"]).menu(["เปลี่ยนชื่อ", "ถอนโปรแกรม"]),
            Row::new("b", "เครื่องคิดเลข").more("Microsoft").cells(["10", "1/1/2569", "1.5 MB"]).menu(["ถอนโปรแกรม"]),
        ]);
        assert_eq!(row_height(&l), 56);
        l.compact = true;
        assert_eq!(row_height(&l), 44, "compact: thinner");
        let r = Rect::new(0, 0, 500, 200);
        assert_eq!(hit_part(r, &l, 100, 10), Some(ListHit::Row(0)));
        let m = more_rect(0, 500, 44, 44);
        assert_eq!(hit_part(r, &l, m.x + 5, m.y + 5), Some(ListHit::More(1)));
        let id = menu_id("apps", "a/b", 1);
        assert_eq!(parse_menu_id(&id), Some(("apps", "a/b", 1)));
        assert_eq!(parse_menu_id("quit"), None, "a menu's own ids are not a row's");
    }

    #[test]
    fn a_picture_keeps_its_shape() {
        assert_eq!(fit_in(32, 32, Rect::new(0, 0, 36, 36)), Rect::new(0, 0, 36, 36));
        assert_eq!(fit_in(64, 32, Rect::new(0, 0, 36, 36)), Rect::new(0, 9, 36, 18));
        assert_eq!(fit_in(0, 32, Rect::new(5, 5, 36, 36)).w, 0);
    }
}
