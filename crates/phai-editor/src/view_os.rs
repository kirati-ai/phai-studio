//! The code editor on a form Phai draws itself (Linux, and a drawn window on Windows): the same
//! editor as Windows' window (view.rs), on the same [`Core`] - its buffer, carets, undo, folds,
//! the keys ([`Core::plain_key`], [`Core::vs_key`]) and typing ([`Core::type_str`]) - drawn by
//! phai-surface's painter in the place of a form's `textarea` ([`phai_surface::own`]). Only how it
//! is drawn and how the pointer reaches it are its own; its calls are view.rs's names (`set_language`,
//! `set_words`, `set_members`, `set_comment`, `change_case`, `text`...), so a program's code is the
//! same on both systems.
//!
//! What it must bear: a file of 100,000 lines (only the rows in view are read and drawn; a long
//! file's folds are found again once typing stops), a line of 50,000 letters (words before the view
//! measured, never drawn; a click found by halving, not letter by letter), Thai (the caret steps by
//! whole clusters, [`next_stop`]), tabs (four spaces wide, as the painter lays them), CR LF (read as
//! LF, as Windows' does), a paste of a whole file (one step to undo).

use std::time::{Duration, Instant};

use phai_surface::own::{Own, OwnDid, OwnKey, OwnLook};
use phai_surface::{rgba, Painter, Rect, Rgb};

use crate::lsp::Completion;
use crate::model::{next_stop, Model};
use crate::state::{token_colour, word_before, Core, KeyDid};
use crate::syntax::{line_tokens, Language};

pub use crate::state::{font_size, respan, set_font_size, set_view_extras, set_view_options, set_word_wrap, tests_in, wrap_by, wrap_points, Change};

/// A control's handle on a drawn form.
pub use phai_ui::os::win::HWND;

/// The words a list shows at most.
const MAX_ROWS: usize = 10;
/// Room inside the box's edge.
const PAD: i32 = 4;

/// The editor's word list under the caret: its own words, or a table's columns after `name.`.
#[derive(Debug, Clone)]
struct List {
    items: Vec<Completion>,
    chosen: usize,
    /// Opened by itself at a call's argument with nothing typed: a suggestion Enter passes by.
    soft: bool,
    /// The first row shown (the choice kept in view).
    first: usize,
}

/// The code editor drawn on a form ([`Own`]).
pub struct Editor {
    core: Core,
    /// The words' size in pixels, as the form's font size says (0: the editor's own, 10 pt).
    px: f32,
    /// The code's face (Options' font, or the system's stand-in for it).
    face: String,
    /// The face asked for, before a stand-in was looked for.
    face_for: String,
    list: Option<List>,
    /// The find bar's words while it is open (Ctrl+F), and where the last hit was.
    find: Option<String>,
    /// The caret to be brought into view at the next drawing (it moved or the words changed).
    follow: bool,
    /// When the words last changed (a long file's folds are found again 400 ms after).
    last_edit: Instant,
    /// Where it was last drawn.
    rect: Rect,
    /// Shift held while the last letter came (Shift+Tab outdents).
    shift: bool,
    /// Drawn with a line round it (`set_framed`, as a form's text box).
    framed: bool,
}

impl Editor {
    /// An editor showing `text`, coloured as `path`'s kind of file.
    pub fn new(text: &str, path: &str) -> Editor {
        let px = pt_to_px(font_size());
        let line_h = (px * 1.45).round() as i32;
        let char_w = (px * 0.6).round() as i32;
        let face = crate::prefs::get().font;
        Editor { core: Core::new(&text.replace("\r\n", "\n"), Language::of(path), line_h, char_w), px, face: face.clone(), face_for: face, list: None, find: None, follow: false, last_edit: Instant::now(), rect: Rect::new(0, 0, 0, 0), shift: false, framed: true }
    }

    /// Its font measured again when the size or the face asked for changed (the form's size,
    /// zoomed; Options' font).
    fn refont(&mut self, p: &mut dyn Painter, form_px: i32) {
        let px = if form_px > 0 { form_px as f32 * 4.0 / 3.0 } else { pt_to_px(self.core.pt) };
        let want = crate::prefs::get().font;
        if (px - self.px).abs() < 0.01 && want == self.face_for && self.core.char_w > 0 {
            return;
        }
        self.px = px;
        self.face = p.stand_in_for(&want).unwrap_or_else(|| want.clone());
        self.face_for = want;
        self.core.char_w = (p.width_face(&self.face, "0000000000", px, false) / 10.0).round().max(1.0) as i32;
        self.core.line_h = (px * 1.45).round().max(8.0) as i32;
    }

    /// How wide `s` stands in the code's face.
    fn width(&self, p: &mut dyn Painter, s: &str) -> i32 {
        if s.is_empty() {
            return 0;
        }
        p.width_face(&self.face, s, self.px, false).round() as i32
    }

    /// Where the words begin across, the view's sideways scroll taken off.
    fn text_x(&self, r: Rect) -> i32 {
        r.x + self.core.gutter() + PAD - self.core.left
    }

    /// The rows in view in `r`.
    fn page(&self, r: Rect) -> usize {
        ((r.h - 2 * PAD).max(0) / self.core.line_h.max(1)).max(1) as usize
    }

    /// The rows worked out again (folds, a long file's late), no wrapping on a drawn form yet.
    fn refresh_rows(&mut self) {
        if self.core.regions_late && self.last_edit.elapsed() >= Duration::from_millis(400) {
            self.core.regions_for = usize::MAX;
            self.core.regions_late = false;
        }
        self.core.refresh_rows_with(&mut |_| Vec::new());
    }

    /// The byte in `line` nearest across `x` (the window's), never inside a Thai cluster: found by
    /// halving over the line's stops, so a line of 50,000 letters takes some twenty measures.
    fn col_at(&self, p: &mut dyn Painter, r: Rect, line: usize, x: i32) -> usize {
        let s = self.core.model.buf.line(line);
        let want = x - self.text_x(r);
        if want <= 0 || s.is_empty() {
            return 0;
        }
        // the stops: where the caret can stand
        let mut stops = vec![0usize];
        let mut i = 0;
        while i < s.len() {
            i = next_stop(&s, i);
            stops.push(i);
        }
        // the first stop at or past `want`, then the nearer of it and the one before
        let (mut lo, mut hi) = (0usize, stops.len() - 1);
        if self.width(p, &s) <= want {
            return s.len();
        }
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.width(p, &s[..stops[mid]]) < want {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let after = stops[lo];
        let before = stops[lo.saturating_sub(1)];
        let (wa, wb) = (self.width(p, &s[..after]), self.width(p, &s[..before]));
        if (want - wb) <= (wa - want) { before } else { after }
    }

    /// The byte offset at (x, y) in `r`.
    fn offset_at(&mut self, p: &mut dyn Painter, r: Rect, x: i32, y: i32) -> usize {
        self.refresh_rows();
        let n = self.core.row_count().max(1);
        let row = (self.core.top as i64 + ((y - r.y - PAD).max(-1) as i64).div_euclid(self.core.line_h.max(1) as i64)).clamp(0, n as i64 - 1) as usize;
        let line = self.core.line_of(row);
        self.core.model.buf.line_start(line) + self.col_at(p, r, line, x)
    }

    /// The caret brought into view: its row between the view's top and bottom, its place across
    /// inside the words' part.
    fn show_caret(&mut self, p: &mut dyn Painter, r: Rect) {
        self.refresh_rows();
        let m = &self.core.model;
        let (line, col) = m.buf.position(m.caret);
        let row = self.core.row_of(line);
        let page = self.page(r);
        if row < self.core.top {
            self.core.top = row;
        } else if row >= self.core.top + page {
            self.core.top = row + 1 - page;
        }
        let s = m.buf.line(line);
        let x = self.width(p, &s[..col.min(s.len())]);
        let room = (r.w - self.core.gutter() - 2 * PAD - 12).max(20);
        if x < self.core.left {
            self.core.left = (x - room / 3).max(0);
        } else if x > self.core.left + room {
            self.core.left = x - room * 2 / 3;
        }
    }

    /// The words changed: the caches learn it, the list goes when it no longer fits.
    fn changed(&mut self) -> OwnDid {
        self.core.note_change();
        self.last_edit = Instant::now();
        self.follow = true;
        OwnDid::changed()
    }

    fn moved(&mut self) -> OwnDid {
        if self.core.ghost.as_ref().is_some_and(|g| g.at != self.core.model.caret || self.core.model.anchor != self.core.model.caret) {
            self.core.ghost = None;
        }
        self.follow = true;
        OwnDid::took()
    }

    /// What a key of [`Core`]'s did, as this control says it.
    fn did(&mut self, d: KeyDid) -> OwnDid {
        match d {
            KeyDid::Done => OwnDid::took(),
            KeyDid::Moved => self.moved(),
            KeyDid::Changed => self.changed(),
            KeyDid::Scrolled => OwnDid::took(),
            KeyDid::Zoom(by) => {
                self.zoom(by);
                OwnDid::took()
            }
            KeyDid::Copy(s, change) => {
                let mut did = if change { self.changed() } else { OwnDid::took() };
                did.copy = (!s.is_empty()).then_some(s);
                did
            }
            KeyDid::Paste => OwnDid { took: true, paste: true, ..OwnDid::default() },
        }
    }

    /// The words larger (`by` 1), smaller (-1), or back to the usual size (0), as Windows' editor.
    fn zoom(&mut self, by: i32) {
        let pt = match by {
            0 => 10,
            _ => (self.core.pt + by).clamp(6, 40),
        };
        self.core.pt = pt;
    }

    /// The editor's own list at the caret: after `name.` that name's members, else its words.
    /// False when it has none to offer.
    fn own_list(&mut self, after_dot: bool) -> bool {
        let items = if after_dot {
            let (start, _) = word_before(&self.core);
            let text = self.core.model.buf.text();
            let before = text[..start.min(text.len())].strip_suffix('.').unwrap_or("");
            let name: String = before.chars().rev().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '"' | '`' | ']' | '[')).collect::<Vec<_>>().into_iter().rev().collect();
            let name = name.trim_matches(|c| matches!(c, '"' | '`' | '[' | ']'));
            match self.core.members.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
                Some((_, m)) => m.clone(),
                None => return false,
            }
        } else {
            if self.core.words.is_empty() {
                return false;
            }
            self.core.words.clone()
        };
        self.core.list_at = word_before(&self.core).0;
        self.core.all_items = items;
        self.filter_list();
        true
    }

    /// The list narrowed to what begins with the word typed (50 at most); none left, or only
    /// what is typed: closed.
    fn filter_list(&mut self) {
        let (_, typed) = word_before(&self.core);
        let lower = typed.to_lowercase();
        let shown: Vec<Completion> = self.core.all_items.iter().filter(|c| c.label.to_lowercase().starts_with(&lower)).take(50).cloned().collect();
        if shown.is_empty() || shown.len() == 1 && shown[0].label == typed {
            self.list = None;
            return;
        }
        let soft = typed.is_empty() && self.core.model.at_argument();
        self.list = Some(List { items: shown, chosen: 0, soft, first: 0 });
    }

    /// The chosen word in place of the one being typed.
    fn accept(&mut self) -> OwnDid {
        let Some(c) = self.list.as_ref().and_then(|l| l.items.get(l.chosen)).cloned() else { return OwnDid::took() };
        let (start, _) = word_before(&self.core);
        self.core.model.anchor = start;
        self.core.model.insert(&c.insert);
        self.list = None;
        self.core.all_items.clear();
        self.changed()
    }

    /// The find bar's next hit (`forward`, else the one before), chosen and brought into view.
    fn find_step(&mut self, forward: bool) -> OwnDid {
        let q = self.find.clone().unwrap_or_default();
        if !q.is_empty() && self.core.model.find_with(&q, self.core.opts, forward) {
            return self.moved();
        }
        OwnDid::took()
    }

    /// After a letter was typed: `.` opens a table's columns, a word begun the editor's words,
    /// typing on narrows an open list (as Windows' editor does).
    fn after_typing(&mut self, s: &str, before_colon: bool) {
        if s == "." || s == "::" || (s == ":" && before_colon) {
            self.list = None;
            self.core.all_items.clear();
            self.core.list_at = word_before(&self.core).0;
            if s == "." {
                self.own_list(true);
            }
        } else if self.list.is_some() {
            if s.chars().all(|c| c.is_alphanumeric() || c == '_') {
                self.filter_list();
            } else {
                self.list = None;
            }
        } else if !self.core.words.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_') && word_before(&self.core).1.chars().count() == 1 {
            self.own_list(false);
        }
    }

    /// Typing that is not a letter: Enter, Tab and Backspace, as [`Core::type_str`] takes them.
    fn type_key(&mut self, s: &str, shift: bool) -> OwnDid {
        self.core.type_str(s, shift);
        let did = self.changed();
        if self.list.is_some() && s == "\u{8}" {
            if word_before(&self.core).1.is_empty() {
                self.list = None;
            } else {
                self.filter_list();
            }
        }
        did
    }

    /// The theme is dark: its ground darker than half.
    fn dark(t: &phai_surface::Theme) -> bool {
        let (r, g, b) = t.window;
        (r as u32 * 3 + g as u32 * 6 + b as u32) / 10 < 128
    }
}

/// Points to pixels at 96 dots an inch.
fn pt_to_px(pt: i32) -> f32 {
    pt.max(1) as f32 * 4.0 / 3.0
}

/// `c` over `ground`, `k` of it (0-255).
fn mix(c: Rgb, ground: Rgb, k: u32) -> Rgb {
    let m = |a: u8, b: u8| ((a as u32 * k + b as u32 * (255 - k)) / 255) as u8;
    (m(c.0, ground.0), m(c.1, ground.1), m(c.2, ground.2))
}

fn solid(c: Rgb) -> u32 {
    rgba(c.0, c.1, c.2, 255)
}

impl Own for Editor {
    fn draw(&mut self, p: &mut dyn Painter, r: Rect, look: &OwnLook) {
        self.rect = r;
        self.refont(p, look.font_size);
        self.refresh_rows();
        self.core.refresh_comments();
        if std::mem::take(&mut self.follow) {
            self.show_caret(p, r);
        }
        let t = look.theme;
        let dark = Editor::dark(t);
        let ground = if t.field_a > 200 { t.field } else { t.window };
        p.fill(r, solid(ground));
        let gutter = self.core.gutter();
        let lh = self.core.line_h;
        let px = self.px;
        let x0 = self.text_x(r);
        let words_left = r.x + gutter;
        let right = r.right();
        let caret = self.core.model.caret;
        let (sa, sb) = self.core.model.selection();
        let (caret_line, _) = self.core.model.buf.position(caret);
        let braces = if sa == sb && crate::prefs::get().braces { self.core.brace_pair() } else { None };
        let numbers = crate::prefs::get().line_numbers;
        let hits = match self.find.as_deref() {
            Some(q) if !q.is_empty() => {
                if self.core.hits_for != self.core.edits || self.core.query != q {
                    self.core.query = q.to_string();
                    self.core.hits = crate::model::find_matches(&self.core.model.buf.text(), q, self.core.opts);
                    self.core.hits_for = self.core.edits;
                }
                true
            }
            _ => false,
        };
        let select_bg = solid(mix(t.accent, ground, if dark { 110 } else { 70 }));
        let line_bg = solid(mix(t.text, ground, 12));
        let hit_bg = solid(mix((0xf5, 0xb0, 0x00), ground, 90));
        let rows = self.page(r) + 1;
        let top = self.core.top;
        let n_rows = self.core.row_count();
        p.clip(Some(r));
        for row in top..(top + rows).min(n_rows) {
            let line = self.core.line_of(row);
            let y = r.y + PAD + (row - top) as i32 * lh;
            let base = y + ((lh as f32 + px * 0.72) / 2.0).round() as i32;
            let s = self.core.model.buf.line(line);
            let start = self.core.model.buf.line_start(line);
            let end = start + s.len();
            if line == caret_line && sa == sb && look.focused {
                p.fill(Rect::new(words_left, y, r.w - gutter, lh), line_bg);
            }
            p.clip(Some(Rect::new(words_left, r.y, (right - words_left).max(0), r.h)));
            // what is chosen, every hit of the find bar, the brackets by the caret
            let span = |p: &mut dyn Painter, me: &Editor, a: usize, b: usize, colour: u32, wide_end: bool| {
                let (a, b) = (a.clamp(start, end) - start, b.clamp(start, end) - start);
                let xa = x0 + me.width(p, &s[..a]);
                let xb = x0 + me.width(p, &s[..b]) + if wide_end { me.core.char_w / 2 } else { 0 };
                if xb > xa && xb > words_left && xa < right {
                    p.fill(Rect::new(xa, y, xb - xa, lh), colour);
                }
            };
            if hits {
                let from = self.core.hits.partition_point(|h| h.1 < start);
                for &(a, b) in self.core.hits[from..].iter().take_while(|h| h.0 <= end) {
                    span(p, self, a, b, hit_bg, false);
                }
            }
            if sa != sb && sa <= end && sb >= start {
                span(p, self, sa, sb, select_bg, sb > end);
            }
            if let Some((a, b)) = braces {
                for at in [a, b] {
                    if at >= start && at < end {
                        span(p, self, at, at + 1, solid(mix(t.dim, ground, 70)), false);
                    }
                }
            }
            // the words, a colour for each kind
            let (tokens, _) = line_tokens(self.core.lang, &s, self.core.comments.get(line).copied().unwrap_or(false));
            let mut x = x0;
            let mut at = 0;
            let put = |p: &mut dyn Painter, piece: &str, colour: Rgb, x: &mut i32| {
                if piece.is_empty() {
                    return;
                }
                let w = self.width(p, piece);
                if *x + w > words_left && *x < right {
                    p.text_face(&self.face, piece, px, *x, base, colour, false);
                }
                *x += w;
            };
            for &(a, b, tok) in &tokens {
                if x >= right {
                    break;
                }
                if a > at {
                    put(p, &s[at..a], t.text, &mut x);
                }
                let colour = token_colour(tok).map_or(t.text, |(_, light, darkc)| if dark { darkc } else { light });
                put(p, &s[a..b.min(s.len())], colour, &mut x);
                at = b.min(s.len());
            }
            if at < s.len() && x < right {
                put(p, &s[at..], t.text, &mut x);
            }
            // a folded block: its `...` after the line
            if self.core.folded.iter().any(|(a, _)| *a == line) {
                let w = self.width(p, " ... ");
                p.fill(Rect::new(x + 4, y + 2, w, lh - 4), solid(mix(t.dim, ground, 60)));
                p.text_face(&self.face, " ... ", px, x + 4, base, t.text, false);
            }
            // the caret
            if look.focused && caret >= start && caret <= end {
                let cx = x0 + self.width(p, &s[..caret - start]);
                if cx >= words_left && cx < right {
                    p.fill(Rect::new(cx, y + 1, 2, lh - 2), solid(t.text));
                }
            }
            for &(_, other) in &self.core.model.extra {
                if look.focused && other >= start && other <= end {
                    let cx = x0 + self.width(p, &s[..other - start]);
                    p.fill(Rect::new(cx, y + 1, 2, lh - 2), solid(t.text));
                }
            }
            p.clip(Some(r));
            // the gutter: the line's number, a box to fold its block
            p.fill(Rect::new(r.x, y, gutter, lh), solid(ground));
            if numbers {
                let label = (line + 1).to_string();
                let w = self.width(p, &label);
                let nx = r.x + gutter - self.core.char_w * 3 - w;
                p.text_face(&self.face, &label, px, nx, base, if line == caret_line { t.text } else { t.dim }, false);
            }
            if self.core.regions.iter().any(|(a, _)| *a == line) {
                let b = (self.core.char_w * 3 / 2).clamp(9, lh - 4);
                let bx = r.x + gutter - self.core.char_w * 2 - b / 2;
                let by = y + (lh - b) / 2;
                let rim = solid(t.dim);
                p.fill(Rect::new(bx, by, b, 1), rim);
                p.fill(Rect::new(bx, by + b - 1, b, 1), rim);
                p.fill(Rect::new(bx, by, 1, b), rim);
                p.fill(Rect::new(bx + b - 1, by, 1, b), rim);
                p.fill(Rect::new(bx + 2, by + b / 2, b - 4, 1), rim);
                if self.core.folded.iter().any(|(a, _)| *a == line) {
                    p.fill(Rect::new(bx + b / 2, by + 2, 1, b - 4), rim);
                }
            }
        }
        // the find bar, at the top right
        if let Some(q) = self.find.as_deref() {
            let label = format!("{} {q}", phai_ui::text::t("Find:"));
            let count = if q.is_empty() { String::new() } else {
                let at = self.core.hits.iter().position(|h| h.0 == sa).map_or(0, |i| i + 1);
                format!("  {at}/{}", self.core.hits.len())
            };
            let words = format!("{label}{count}");
            let w = (p.width(&words, 13.0, false).round() as i32 + 24).max(200).min(r.w - 8);
            let bar = Rect::new(right - w - 18, r.y + 4, w, 26);
            p.fill(bar, solid(t.menu));
            p.fill(Rect::new(bar.x, bar.bottom() - 2, bar.w, 2), solid(t.accent));
            p.text(&words, 13.0, bar.x + 10, bar.y + 18, t.text, false);
        }
        // a thin scroll bar at the right: where the view is in the file
        if n_rows > rows {
            let track = r.h - 4;
            let len = ((rows as f32 / n_rows as f32) * track as f32).max(16.0) as i32;
            let at = ((top as f32 / n_rows.max(1) as f32) * track as f32) as i32;
            p.fill(Rect::new(right - 7, r.y + 2 + at.min(track - len), 5, len), solid(mix(t.dim, ground, 120)));
        }
        p.clip(None);
        // the line round it, the accent's while it has the keyboard
        if self.framed {
            let rim = solid(if look.focused { t.accent } else { mix(t.dim, ground, 150) });
            p.fill(Rect::new(r.x, r.y, r.w, 1), rim);
            p.fill(Rect::new(r.x, r.bottom() - 1, r.w, 1), rim);
            p.fill(Rect::new(r.x, r.y, 1, r.h), rim);
            p.fill(Rect::new(right - 1, r.y, 1, r.h), rim);
        }
    }

    fn draw_over(&mut self, p: &mut dyn Painter, r: Rect, area: Rect, look: &OwnLook) {
        let Some(list) = self.list.as_ref().filter(|_| look.focused) else { return };
        let t = look.theme;
        let m = &self.core.model;
        let (line, col) = m.buf.position(m.caret);
        let row = self.core.row_of(line);
        if row < self.core.top || row > self.core.top + self.page(r) {
            return;
        }
        let s = m.buf.line(line);
        let cx = self.text_x(r) + self.width(p, &s[..col.min(s.len())]);
        let cy = r.y + PAD + (row - self.core.top) as i32 * self.core.line_h + self.core.line_h;
        let size = 13.0;
        let row_h = 22;
        let shown: Vec<&Completion> = list.items.iter().skip(list.first).take(MAX_ROWS).collect();
        let detail = |c: &Completion| crate::popup::detail_of(c);
        let label_w = shown.iter().map(|c| p.width(&c.label, size, false) as i32).max().unwrap_or(0);
        let detail_w = shown.iter().map(|c| p.width(&detail(c), size, false) as i32).max().unwrap_or(0);
        let w = (label_w + if detail_w > 0 { 24 + detail_w } else { 0 } + 20).clamp(120, 560);
        let h = shown.len() as i32 * row_h + 8;
        let x = cx.min(area.right() - w).max(area.x);
        // under the caret's line, above it where the window ends
        let y = if cy + h > area.bottom() { cy - self.core.line_h - h } else { cy };
        let bx = Rect::new(x, y, w, h);
        p.shadow(bx, 6.0);
        p.fill(bx, solid(t.menu));
        for (i, c) in shown.iter().enumerate() {
            let ry = y + 4 + i as i32 * row_h;
            let chosen = list.first + i == list.chosen;
            if chosen {
                let rr = Rect::new(x + 2, ry, w - 4, row_h);
                if list.soft {
                    let a = solid(t.accent);
                    p.fill(Rect::new(rr.x, rr.y, rr.w, 1), a);
                    p.fill(Rect::new(rr.x, rr.bottom() - 1, rr.w, 1), a);
                } else {
                    p.fill(rr, solid(mix(t.accent, t.menu, 70)));
                }
            }
            p.text(&c.label, size, x + 10, ry + 16, t.text, false);
            let d = detail(c);
            if !d.is_empty() {
                let dw = p.width(&d, size, false) as i32;
                p.text(&d, size, x + w - 10 - dw, ry + 16, t.dim, false);
            }
        }
        // the chosen word's guide beside the list: how it is written, what it does
        if let Some(text) = list.items.get(list.chosen).map(crate::popup::guide_text).filter(|g| !g.is_empty()) {
            let lines: Vec<&str> = text.lines().take(14).collect();
            let gw = lines.iter().map(|l| p.width(l, size, false) as i32).max().unwrap_or(0) + 20;
            let gh = lines.len() as i32 * 18 + 10;
            let gx = if x + w + 2 + gw <= area.right() { x + w + 2 } else { (x - gw - 2).max(area.x) };
            let g = Rect::new(gx, y, gw, gh);
            p.shadow(g, 6.0);
            p.fill(g, solid(t.menu));
            for (i, l) in lines.iter().enumerate() {
                p.text(l, size, gx + 10, y + 18 + i as i32 * 18, if i == 0 { t.text } else { t.dim }, i == 0);
            }
        }
    }

    fn key(&mut self, p: &mut dyn Painter, r: Rect, k: OwnKey) -> OwnDid {
        let OwnKey { vk, ctrl, shift, .. } = k;
        // the find bar open: its words typed, Enter and F3 the next hit, Escape closes it
        if self.find.is_some() {
            match (vk, ctrl) {
                (0x1B, _) => {
                    self.find = None;
                    self.core.hits.clear();
                    return OwnDid::took();
                }
                (0x08, false) => {
                    if let Some(q) = self.find.as_mut() {
                        q.pop();
                    }
                    self.core.hits_for = usize::MAX;
                    return self.find_step(true);
                }
                (0x0D, _) | (0x72, _) => {
                    let did = self.find_step(!shift);
                    self.show_caret(p, r);
                    return did;
                }
                (0x56, true) => return OwnDid { took: true, paste: true, ..OwnDid::default() },
                _ => {}
            }
        }
        // an open list takes the arrows, Enter, Tab and Escape
        if let Some(list) = self.list.as_mut() {
            let n = list.items.len().max(1);
            match vk {
                0x26 | 0x28 => {
                    list.chosen = (list.chosen as i64 + if vk == 0x26 { -1 } else { 1 }).rem_euclid(n as i64) as usize;
                    list.soft = false;
                    if list.chosen < list.first {
                        list.first = list.chosen;
                    } else if list.chosen >= list.first + MAX_ROWS {
                        list.first = list.chosen + 1 - MAX_ROWS;
                    }
                    return OwnDid::took();
                }
                0x0D if list.soft => self.list = None,
                0x0D | 0x09 => return self.accept(),
                0x1B => {
                    self.list = None;
                    return OwnDid::took();
                }
                0x25 | 0x27 | 0x24 | 0x23 | 0x21 | 0x22 => self.list = None,
                _ => {}
            }
        }
        // a grey suggestion: Escape puts it away
        if vk == 0x1B && self.core.ghost.take().is_some() {
            return OwnDid::took();
        }
        // Escape ends a snippet being filled in
        if vk == 0x1B && self.core.model.snippet.take().is_some() {
            return OwnDid::took();
        }
        // several carets: Escape leaves the main one, Delete works at each, a move leaves the main one
        if !self.core.model.extra.is_empty() {
            match vk {
                0x1B => {
                    self.core.model.extra.clear();
                    return self.moved();
                }
                0x2E => {
                    self.core.model.delete_all();
                    return self.changed();
                }
                0x21..=0x28 => self.core.model.extra.clear(),
                _ => {}
            }
        }
        if let Some(d) = self.core.vs_key(vk, ctrl, shift) {
            return self.did(d);
        }
        // Ctrl+Space, or Ctrl+J: the editor's own words
        if (vk == 0x20 || vk == 0x4A && !shift) && ctrl {
            let dot = {
                let (start, _) = word_before(&self.core);
                start > 0 && self.core.model.buf.text().as_bytes().get(start - 1) == Some(&b'.')
            };
            self.own_list(dot);
            return OwnDid::took();
        }
        // Ctrl+/: the lines commented, or a comment taken off
        if ctrl && (vk == 0xBF || vk == 0x6F) {
            let mark = self.core.lang.comment_mark();
            self.core.model.toggle_comment(mark);
            return self.changed();
        }
        match (vk, ctrl) {
            (0x46, true) => {
                // what is chosen (on one line) is what is looked for
                let chosen = self.core.model.selected_text();
                self.find = Some(if chosen.is_empty() || chosen.contains('\n') { self.find.take().unwrap_or_default() } else { chosen });
                self.core.hits_for = usize::MAX;
                return OwnDid::took();
            }
            (0x72, _) => {
                if self.find.is_none() {
                    self.find = Some(self.core.query.clone());
                }
                return self.find_step(!shift);
            }
            _ => {}
        }
        // Ctrl+= larger, Ctrl+- smaller, Ctrl+0 back to the usual size
        if ctrl && matches!(vk, 0xBB | 0x6B | 0x6D | 0xBD | 0x30 | 0x60) {
            self.zoom(match vk {
                0xBB | 0x6B => 1,
                0x6D | 0xBD => -1,
                _ => 0,
            });
            return OwnDid::took();
        }
        let page = self.page(r).saturating_sub(1).max(1);
        if let Some(d) = self.core.plain_key(vk, ctrl, shift, page) {
            return self.did(d);
        }
        // Enter, Tab and Backspace type, as Windows' character messages after the key
        match (vk, ctrl) {
            (0x0D, false) => self.type_key("\n", shift),
            (0x09, false) => self.type_key("\t", shift),
            (0x08, false) => self.type_key("\u{8}", shift),
            _ => OwnDid::default(),
        }
    }

    fn type_text(&mut self, _p: &mut dyn Painter, _r: Rect, s: &str) -> OwnDid {
        if s.is_empty() || s.chars().any(|c| c.is_control() && c != '\t') {
            return OwnDid::default();
        }
        if let Some(q) = self.find.as_mut() {
            q.push_str(s);
            self.core.hits_for = usize::MAX;
            // typed on: the first hit from where the last one began
            let (a, _) = self.core.model.selection();
            self.core.model.caret = a;
            self.core.model.anchor = a;
            return self.find_step(true);
        }
        let before_colon = {
            let m = &self.core.model;
            let (line, col) = m.buf.position(m.caret);
            m.buf.line(line)[..col].ends_with(':')
        };
        // an input method's word comes whole: typed as one
        let typed = if s.chars().count() == 1 { self.core.type_str(s, self.shift) } else {
            self.core.model.type_text(s);
            Some(s.to_string())
        };
        let did = self.changed();
        if let Some(t) = typed {
            self.after_typing(&t, before_colon);
        }
        did
    }

    fn press(&mut self, p: &mut dyn Painter, r: Rect, x: i32, y: i32, clicks: u32, shift: bool) -> OwnDid {
        self.list = None;
        // the gutter: a fold box opens or folds its block
        if x < r.x + self.core.gutter() {
            self.refresh_rows();
            let row = self.core.top + ((y - r.y - PAD).max(0) / self.core.line_h.max(1)) as usize;
            if row < self.core.row_count() {
                let line = self.core.line_of(row);
                if self.core.regions.iter().any(|(a, _)| *a == line) && x >= r.x + self.core.gutter() - self.core.char_w * 4 {
                    self.core.toggle_fold(line);
                    self.core.rows.clear();
                    self.refresh_rows();
                    self.core.top = self.core.top.min(self.core.row_count().saturating_sub(1));
                    return OwnDid::took();
                }
                // a click on a line's number chooses the line
                let m = &mut self.core.model;
                let start = m.buf.line_start(line);
                let end = if line + 1 < m.buf.line_count() { m.buf.line_start(line + 1) } else { m.buf.len() };
                m.anchor = if shift { m.anchor } else { start };
                m.caret = end;
                self.core.dragging = true;
                return self.moved();
            }
            return OwnDid::took();
        }
        let at = self.offset_at(p, r, x, y);
        let m = &mut self.core.model;
        m.extra.clear();
        match clicks {
            2 => m.select_word(at),
            3 => {
                let line = m.buf.position(at).0;
                m.anchor = m.buf.line_start(line);
                m.caret = if line + 1 < m.buf.line_count() { m.buf.line_start(line + 1) } else { m.buf.len() };
            }
            _ => {
                m.caret = at;
                if !shift {
                    m.anchor = at;
                }
            }
        }
        self.core.dragging = clicks == 1;
        self.moved()
    }

    fn drag(&mut self, p: &mut dyn Painter, r: Rect, x: i32, y: i32) -> OwnDid {
        if !self.core.dragging {
            return OwnDid::default();
        }
        // past the top or the bottom: the view follows, a row at a time
        let page = self.page(r);
        if y < r.y && self.core.top > 0 {
            self.core.top -= 1;
        } else if y > r.bottom() && self.core.top + page < self.core.row_count() {
            self.core.top += 1;
        }
        let at = self.offset_at(p, r, x.max(r.x + self.core.gutter()), y);
        if at == self.core.model.caret {
            return OwnDid::default();
        }
        self.core.model.caret = at;
        OwnDid::took()
    }

    fn release(&mut self) {
        self.core.dragging = false;
    }

    fn wheel(&mut self, r: Rect, lines: i32, ctrl: bool) -> OwnDid {
        if ctrl {
            self.zoom(if lines < 0 { 1 } else { -1 });
            return OwnDid::took();
        }
        self.refresh_rows();
        let page = self.page(r);
        let most = self.core.row_count().saturating_sub(page.max(1)) as i64;
        self.core.top = (self.core.top as i64 + lines as i64 * 3).clamp(0, most.max(0)) as usize;
        self.list = None;
        OwnDid::took()
    }

    fn paste(&mut self, s: &str) -> OwnDid {
        if let Some(q) = self.find.as_mut() {
            q.push_str(s.lines().next().unwrap_or(""));
            self.core.hits_for = usize::MAX;
            return self.find_step(true);
        }
        self.core.paste(s);
        self.changed()
    }

    fn focus(&mut self, on: bool) {
        if !on {
            self.list = None;
        }
    }

    fn text(&self) -> String {
        self.core.model.buf.text()
    }

    fn set_text(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n");
        self.core.model = Model::new(&s);
        self.core.folded.clear();
        self.core.top = 0;
        self.core.left = 0;
        self.list = None;
        self.core.note_change();
        self.last_edit = Instant::now();
    }

    fn selection(&self) -> (usize, usize) {
        self.core.model.selection()
    }

    fn select(&mut self, a: usize, b: usize) {
        let m = &mut self.core.model;
        let len = m.buf.len();
        m.extra.clear();
        m.anchor = a.min(len);
        m.caret = b.min(len);
        self.follow = true;
    }

    fn replace_selection(&mut self, s: &str) {
        self.core.model.insert(&s.replace("\r\n", "\n"));
        self.changed();
    }

    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// `f` with the editor of control `h` (None: `h` is no code editor).
fn with<R>(h: HWND, f: impl FnOnce(&mut Editor) -> R) -> Option<R> {
    phai_ui::os::own::with(h, |o| o.as_any().downcast_mut::<Editor>().map(f)).flatten()
}

/// The form's text area `h` made a code editor showing its words, coloured as `path`'s kind of
/// file (Studio writes this for a `textarea` with a `language`, as Windows' [`create`] in its place).
pub fn attach(h: HWND, path: &str) -> HWND {
    let text = phai_ui::os::ctl::TextBox(h).text();
    phai_ui::os::own::attach(h, Box::new(Editor::new(&text, path)));
    h
}

/// An editor showing `text` in the form's text area `h` ([`attach`] with its words).
pub fn create_in(h: HWND, text: &str, path: &str) -> HWND {
    phai_ui::os::own::attach(h, Box::new(Editor::new(text, path)));
    h
}

/// The language its colours are for (a form's `language`).
pub fn set_language(h: HWND, lang: Language) {
    with(h, |v| v.core.lang = lang);
}

/// A line round it in the theme's colours - on a form, beside text boxes.
pub fn set_framed(h: HWND, on: bool) {
    with(h, |v| v.framed = on);
}

/// The editor's own completions: `words` offered as a word is typed (and with Ctrl+Space).
pub fn set_words(h: HWND, words: Vec<Completion>) {
    with(h, |v| v.core.words = words);
}

/// After `name.` the words of `name` - each table's columns.
pub fn set_members(h: HWND, members: Vec<(String, Vec<Completion>)>) {
    with(h, |v| v.core.members = members);
}

/// A word list item: what it shows, what it puts in, what it is.
pub fn word(label: &str, detail: &str) -> Completion {
    Completion { label: label.to_string(), insert: label.to_string(), detail: detail.to_string(), doc: String::new() }
}

/// Ctrl+K, Ctrl+C (`on`) and Ctrl+K, Ctrl+U from a menu: the chosen lines commented, or not.
pub fn set_comment(h: HWND, on: bool) {
    with(h, |v| {
        let mark = v.core.lang.comment_mark();
        v.core.model.set_comment(mark, on);
        v.changed();
    });
}

/// Edit > Advanced > Make Uppercase (`upper`) or Make Lowercase.
pub fn change_case(h: HWND, upper: bool) {
    with(h, |v| {
        v.core.model.change_case(upper);
        v.changed();
    });
}

/// Its words, lines ending in `\n`.
pub fn text(h: HWND) -> String {
    with(h, |v| v.core.model.buf.text()).unwrap_or_default()
}

/// The words chosen.
pub fn selected_text(h: HWND) -> String {
    with(h, |v| v.core.model.selected_text()).unwrap_or_default()
}

/// Goes up by one each time the words change.
pub fn version(h: HWND) -> i64 {
    with(h, |v| v.core.version).unwrap_or(0)
}

/// Words in at the caret, in place of what is chosen.
pub fn insert_text(h: HWND, s: &str) {
    with(h, |v| v.replace_selection(s));
}

/// Undo (`back`) or redo.
pub fn undo_redo(h: HWND, back: bool) {
    with(h, |v| {
        if back {
            v.core.model.undo();
        } else {
            v.core.model.redo();
        }
        v.changed();
    });
}

/// The caret's line and column (from 1), as the status bar says them.
pub fn caret_position(h: HWND) -> (usize, usize) {
    with(h, |v| {
        let m = &v.core.model;
        let (l, c) = m.buf.position(m.caret);
        (l + 1, m.buf.line(l)[..c].chars().count() + 1)
    })
    .unwrap_or((1, 1))
}

/// The caret to `line` and `column` (from 1), brought into view.
pub fn go_to(h: HWND, line: usize, column: usize) {
    with(h, |v| {
        let m = &mut v.core.model;
        let l = line.saturating_sub(1).min(m.buf.line_count() - 1);
        let s = m.buf.line(l);
        let col = s.char_indices().nth(column.saturating_sub(1)).map_or(s.len(), |(i, _)| i);
        m.caret = m.buf.line_start(l) + col;
        m.anchor = m.caret;
        v.follow = true;
    });
}

/// The find bar opened with `query` (Ctrl+F's, from a menu), its first hit chosen.
pub fn find_text(h: HWND, query: &str, _replacing: bool) {
    with(h, |v| {
        v.find = Some(query.to_string());
        v.core.hits_for = usize::MAX;
        v.find_step(true);
    });
}

/// The words' size, as Windows' editor: Ctrl+= larger (1), Ctrl+- smaller (-1), 0 the usual.
pub fn zoom(h: HWND, by: i32) {
    with(h, |v| v.zoom(by));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A painter that measures as a fixed-width face does: 8 pixels a letter, a Thai mark none.
    struct Mono(Vec<(String, i32)>);
    impl Painter for Mono {
        fn fill(&mut self, _: Rect, _: u32) {}
        fn round(&mut self, _: Rect, _: f32, _: &mut dyn FnMut(i32, i32, f32) -> u32) {}
        fn glass(&mut self, _: Rect, _: f32, _: f32, _: f32) {}
        fn text(&mut self, s: &str, size: f32, x: i32, _: i32, _: (u8, u8, u8), b: bool) -> f32 {
            self.0.push((s.to_string(), x));
            self.width(s, size, b)
        }
        fn width(&mut self, s: &str, _: f32, _: bool) -> f32 {
            s.chars().filter(|c| !matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E)).map(|c| if c == '\t' { 32.0 } else { 8.0 }).sum()
        }
        fn icon(&mut self, _: &str, _: i32, _: i32, _: (u8, u8, u8)) {}
    }

    fn look(t: &phai_surface::Theme) -> OwnLook<'_> {
        OwnLook { focused: true, phase: 0.0, theme: t, font_size: 0 }
    }

    fn key(e: &mut Editor, vk: u16, ctrl: bool, shift: bool) -> OwnDid {
        let r = e.rect;
        e.key(&mut Mono(vec![]), r, OwnKey { vk, ctrl, shift, alt: false })
    }

    fn typed(e: &mut Editor, s: &str) -> OwnDid {
        let r = e.rect;
        let mut did = OwnDid::default();
        for c in s.chars() {
            did = e.type_text(&mut Mono(vec![]), r, &c.to_string());
        }
        did
    }

    fn drawn(e: &mut Editor) -> Vec<(String, i32)> {
        let t = phai_surface::Theme::LIGHT;
        let mut p = Mono(vec![]);
        e.draw(&mut p, Rect::new(0, 0, 600, 300), &look(&t));
        p.0
    }

    #[test]
    fn keys_and_typing_are_windows_ones() {
        let mut e = Editor::new("fn main() {\n}\n", "a.rs");
        drawn(&mut e);
        typed(&mut e, "// x");
        assert!(e.text().starts_with("// xfn main()"));
        // Ctrl+Z takes it back, Ctrl+Y puts it again
        assert!(key(&mut e, 0x5A, true, false).changed);
        while e.core.model.can_undo() {
            key(&mut e, 0x5A, true, false);
        }
        assert_eq!(e.text(), "fn main() {\n}\n");
        for _ in 0..8 {
            if e.text().starts_with("// x") {
                break;
            }
            key(&mut e, 0x59, true, false);
        }
        assert!(e.text().starts_with("// x"));
        // End, Enter: a new line indented under the block
        key(&mut e, 0x23, false, false);
        key(&mut e, 0x0D, false, false);
        typed(&mut e, "let a = (1");
        assert!(e.text().contains("{\n    let a = (1)\n}"), "{:?}", e.text());
        // Ctrl+A, Ctrl+C: all of it for the clipboard; Ctrl+V asks for the clipboard's words
        key(&mut e, 0x41, true, false);
        assert_eq!(key(&mut e, 0x43, true, false).copy.as_deref(), Some(e.text().as_str()));
        assert!(key(&mut e, 0x56, true, false).paste);
        e.paste("x");
        assert_eq!(e.text(), "x");
        // Ctrl+/ comments the line, in the file's language
        key(&mut e, 0xBF, true, false);
        assert_eq!(e.text(), "// x");
        // Backspace and Tab come as keys on a drawn form
        key(&mut e, 0x08, false, false);
        assert_eq!(e.text(), "// ");
        key(&mut e, 0x09, false, false);
        assert_eq!(e.text(), "//  ");
    }

    #[test]
    fn thai_is_never_split_by_the_caret() {
        let mut e = Editor::new("น้ำ ไทย", "a.txt");
        drawn(&mut e);
        e.select(0, 0);
        key(&mut e, 0x27, false, false);
        // น้ำ: น with its two marks is one step, then ำ
        let c = e.core.model.caret;
        assert!(c == "น้".len() || c == "น้ำ".len(), "{c}");
        // a click in the middle of a cluster lands on its edge
        let r = e.rect;
        let x = e.text_x(r) + 4;
        let at = e.offset_at(&mut Mono(vec![]), r, x, r.y + PAD + 2);
        assert!("น้ำ ไทย".is_char_boundary(at) && (at == 0 || at >= "น้".len()), "{at}");
    }

    #[test]
    fn its_own_words_and_a_tables_columns() {
        let mut e = Editor::new("", "q.sql");
        drawn(&mut e);
        e.core.words = vec![word("SELECT", "keyword"), word("customer", "table")];
        e.core.members = vec![("customer".into(), vec![word("id", "INTEGER"), word("name", "TEXT")])];
        typed(&mut e, "s");
        assert_eq!(e.list.as_ref().map(|l| l.items[0].label.clone()).as_deref(), Some("SELECT"));
        key(&mut e, 0x09, false, false);
        assert_eq!(e.text(), "SELECT");
        typed(&mut e, " customer.");
        let names: Vec<String> = e.list.as_ref().map(|l| l.items.iter().map(|c| c.label.clone()).collect()).unwrap_or_default();
        assert_eq!(names, ["id", "name"]);
        key(&mut e, 0x28, false, false);
        key(&mut e, 0x0D, false, false);
        assert_eq!(e.text(), "SELECT customer.name");
        // the list is drawn over the rest, under the caret
        let t = phai_surface::Theme::LIGHT;
        typed(&mut e, " c");
        let mut p = Mono(vec![]);
        e.draw_over(&mut p, e.rect, Rect::new(0, 0, 800, 600), &look(&t));
        assert!(p.0.iter().any(|(s, _)| s == "customer"), "{:?}", p.0);
    }

    #[test]
    fn a_big_file_draws_only_what_is_in_view() {
        let text: String = (0..100_000).map(|i| format!("let x{i} = {i}; // line\n")).collect();
        let t0 = Instant::now();
        let mut e = Editor::new(&text, "a.rs");
        let drawn_first = drawn(&mut e);
        let open = t0.elapsed();
        assert!(drawn_first.len() < 2_000, "only the rows in view: {}", drawn_first.len());
        // Ctrl+End, then typing at the end
        key(&mut e, 0x23, true, false);
        drawn(&mut e);
        assert!(e.core.top > 99_000, "{}", e.core.top);
        let t1 = Instant::now();
        for _ in 0..50 {
            typed(&mut e, "x");
            drawn(&mut e);
        }
        let typing = t1.elapsed() / 50;
        // the wheel a long way down and back
        let t2 = Instant::now();
        let r = e.rect;
        for _ in 0..50 {
            e.wheel(r, -100, false);
            drawn(&mut e);
        }
        let scroll = t2.elapsed() / 50;
        eprintln!("100,000 lines: open and drawn {open:?}, a letter typed and drawn {typing:?}, a wheel and drawn {scroll:?}");
        // a line of 50,000 letters: drawn and clicked in, the caret at its end
        let long = "ก".repeat(25_000) + &"a".repeat(25_000);
        let mut e = Editor::new(&long, "a.txt");
        let t3 = Instant::now();
        drawn(&mut e);
        key(&mut e, 0x23, false, false);
        drawn(&mut e);
        let r = e.rect;
        let at = e.offset_at(&mut Mono(vec![]), r, r.right() - 20, r.y + PAD + 2);
        let long_line = t3.elapsed();
        assert!(long.is_char_boundary(at) && at > 0);
        eprintln!("a line of 50,000 letters: drawn at its start and end and clicked {long_line:?}");
        // a paste of a whole file is one step back
        let mut e = Editor::new("", "a.rs");
        drawn(&mut e);
        e.paste(&text);
        assert_eq!(e.text().len(), text.len());
        key(&mut e, 0x5A, true, false);
        assert_eq!(e.text(), "");
    }

    #[test]
    fn folds_and_the_programs_calls() {
        let mut e = Editor::new("fn a() {\n    1\n}\nfn b() {}\n", "a.rs");
        drawn(&mut e);
        assert_eq!(e.core.regions, [(0, 2)]);
        // a click on the fold box hides the block's lines
        let r = e.rect;
        let x = r.x + e.core.gutter() - e.core.char_w * 2;
        e.press(&mut Mono(vec![]), r, x, r.y + PAD + 2, 1, false);
        drawn(&mut e);
        assert_eq!(e.core.row_count(), 3, "{:?}", e.core.rows);
        // CR LF read as LF; set_text and the choice as a TextBox gives them
        e.set_text("a\r\nb");
        assert_eq!(e.text(), "a\nb");
        e.select(2, 3);
        assert_eq!(e.selection(), (2, 3));
        e.replace_selection("ข");
        assert_eq!(e.text(), "a\nข");
    }

    /// The editor on a drawn form, drawn by the renderer Linux's windows use (phai-display's fonts): SQL's
    /// keywords in their colour, Thai in a comment, the list of words open. `PHAI_EDITOR_SHOT=<file.png>`
    /// keeps the picture.
    #[test]
    fn drawn_on_a_form_as_on_linux() {
        use phai_surface::{Control, Form, Kind, Live, LEFT, TOP};
        static F: Form<'static> = Form { name: "Q", title: "", size: [640, 300], controls: &[
            Control { kind: Kind::Label, id: "l", text: "Run SQL query/queries on table customer:", bounds: [10, 8, 600, 22], anchor: LEFT | TOP, class: "", image: "", font_size: 0, bold: true, on_click: "" },
            Control { kind: Kind::Text, id: "sql", text: "", bounds: [10, 34, 620, 256], anchor: LEFT | TOP, class: "", image: "", font_size: 0, bold: false, on_click: "" },
        ] };
        struct P(Live);
        impl phai_ui::drawn::Program for P {
            fn form(&self) -> &Form<'static> { &F }
            fn live(&self) -> &Live { &self.0 }
            fn live_mut(&mut self) -> &mut Live { &mut self.0 }
            fn clicked(&mut self, _c: &Control<'static>) {}
        }
        let mut e = Editor::new("-- ลูกค้าทั้งหมด เรียงตามชื่อ\nSELECT * FROM \"customer\" WHERE 1\nORDER BY name;\n\n", "q.sql");
        e.core.words = vec![word("SELECT", "keyword"), word("customer", "table"), word("count", "function")];
        e.core.members = vec![("customer".into(), vec![word("id", "INTEGER \u{b7} customer"), word("name", "TEXT \u{b7} customer"), word("phone", "TEXT \u{b7} customer")])];
        e.select(e.text().len(), e.text().len());
        let mut live = Live::default();
        live.focus = Some("sql".into());
        live.theme = phai_surface::Theme::LIGHT;
        // the caret's line known before the first drawing (the list is placed under it)
        drawn(&mut e);
        typed(&mut e, "SELECT c");
        let owned = phai_surface::own::Owned::new(Box::new(e));
        live.owned.insert("sql".into(), owned.clone());
        let mut p = P(live);
        let c = phai_ui::drawn::picture(&mut p, None);
        if let Ok(out) = std::env::var("PHAI_EDITOR_SHOT") {
            phai_ui::drawn::save_png(&c, std::path::Path::new(&out)).expect("the picture");
        }
        // the keyword's blue is there (SELECT), and the list's words
        let blue = c.px.iter().filter(|&&px| {
            let (r, g, b) = ((px >> 16) & 0xff, (px >> 8) & 0xff, px & 0xff);
            b > 120 && r < 60 && g < 110
        }).count();
        assert!(blue > 30, "keywords drawn in their colour: {blue}");
        let mut g = owned.lock();
        let ed = g.as_any().downcast_mut::<Editor>().expect("the editor");
        assert!(ed.list.as_ref().is_some_and(|l| l.items[0].label == "count" || l.items[0].label == "customer"));
    }

    /// An IDE's tabs: a document shown in the form's text area, another shown in its place, then the first
    /// again - its own editor taken back whole (its words, caret, scroll and undo), not made anew from its words.
    #[test]
    fn a_document_s_editor_kept_while_another_is_shown() {
        use phai_ui::os::form;
        let (_win, area) = form::window("Tabs", "แท็บ", (640, 400), true);
        let p = form::Place { x: 0, y: 0, w: 600, h: 300, anchor: "", dock: "none", within: (640, 400), phone: "read" };
        let h = form::control(area, "textarea", "code", "", "", p);
        let words: String = (0..1000).map(|i| format!("let ตัวแปร{i} = {i};\n")).collect();
        create_in(h, &words, "a.rs");
        insert_text(h, "// หนึ่ง\n");
        go_to(h, 700, 5);
        with(h, |v| v.core.top = 690);
        let first = phai_ui::os::own::owned(h).expect("its editor");
        // another document in the same place
        create_in(h, "fn main() {}\n", "b.rs");
        assert_eq!(text(h), "fn main() {}\n");
        undo_redo(h, true);
        assert_eq!(text(h), "fn main() {}\n", "the other's undo is its own");
        // the first again: as it was left
        assert!(phai_ui::os::own::attach_owned(h, first));
        assert!(text(h).starts_with("// หนึ่ง\nlet ตัวแปร0"));
        assert_eq!(caret_position(h), (700, 5));
        assert_eq!(with(h, |v| v.core.top), Some(690), "its scroll kept");
        undo_redo(h, true);
        assert_eq!(text(h), words, "its undo kept");
        undo_redo(h, false);
        assert!(text(h).starts_with("// หนึ่ง\n"));
        // a control that is no text area takes none
        let b = form::control(area, "button", "b", "", "", p);
        assert!(!phai_ui::os::own::attach_owned(b, phai_ui::os::own::owned(h).unwrap()));
        assert!(phai_ui::os::own::owned(b).is_none());
    }
}
