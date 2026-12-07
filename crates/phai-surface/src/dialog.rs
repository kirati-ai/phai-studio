//! A box that asks the person something and waits (modal): a message, perhaps a line to type, and
//! buttons, as a web page's `alert()`, `confirm()` and `prompt()` ask (HTML's simple dialogs) or a
//! program asks "save first?". The program opens it ([`crate::Live::dialog`]); phai-app draws it
//! over everything with the window dimmed behind, sends a button's id to the program
//! (`Program::dialog`), takes Enter as the main button and Escape as the cancel one, and types into
//! its line. It sits at the top middle of the window, under the toolbar, as Chrome puts a page's.

use crate::{edit, fit, rgba, Edit, Painter, Rect, Theme};

/// A dialog open in the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dialog {
    /// Who asks (a web page's site: "th.wikipedia.org บอกว่า").
    pub title: String,
    pub message: String,
    /// A line to type in (`prompt()`), with what is typed.
    pub input: Option<Edit>,
    /// (id, words), left to right; the last is the main one (Enter).
    pub buttons: Vec<(String, String)>,
    /// The button Escape presses (cancel), if any.
    pub cancel: Option<usize>,
    /// How far from the window's top it sits (under the toolbar).
    pub top: i32,
    /// Labelled lines to type in, one under another (a Find and Replace window: "ค้นหาคำว่า",
    /// "แทนที่ด้วย"); beside or instead of `input`. Tab and Shift+Tab move between them, a click
    /// focuses one. With none, `input` (if any) has the keyboard as it always had.
    pub fields: Vec<(String, Edit)>,
    /// The field with the keyboard (of `fields`).
    pub focus: usize,
    /// Tick boxes under the fields: (id, words, ticked). A click turns one. An id written
    /// `group=value` is a round choice (a radio button): choosing it takes the choice from the
    /// others of its group, and choosing it again keeps it ([`Dialog::toggle`], [`radio`]).
    pub ticks: Vec<(String, String, bool)>,
}

/// The group of a round choice's id (`format=red` is in `format`); None for a tick box.
pub fn radio_group(id: &str) -> Option<&str> {
    id.split_once('=').map(|(g, _)| g)
}

/// The value chosen in `group` among a dialog's answered ticks (`format=red` gives `red`).
pub fn radio<'a>(ticks: &'a [(String, bool)], group: &str) -> Option<&'a str> {
    ticks.iter().find(|(id, on)| *on && radio_group(id) == Some(group)).and_then(|(id, _)| id.split_once('=')).map(|(_, v)| v)
}

/// What lies under the pointer in an open dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogHit {
    /// A button's id.
    Button(String),
    /// The line of `input`.
    Input,
    /// A field's index.
    Field(usize),
    /// A tick box's index.
    Tick(usize),
}

/// Where everything is in a dialog (see [`Dialog::layout`]).
#[derive(Debug, Clone, Default)]
pub struct DialogLayout {
    pub card: Rect,
    pub input: Option<Rect>,
    /// Each field: its label's place and its box.
    pub fields: Vec<(Rect, Rect)>,
    /// Each tick: its whole row (box and words).
    pub ticks: Vec<Rect>,
    pub buttons: Vec<Rect>,
}

const W: i32 = 440;
const PAD: i32 = 22;
const BUTTON_H: i32 = 34;
const TICK_H: i32 = 28;

impl Dialog {
    /// A message with one OK (alert).
    pub fn alert(title: &str, message: &str, ok: &str) -> Dialog {
        Dialog { title: title.into(), message: message.into(), buttons: vec![("ok".into(), ok.into())], cancel: Some(0), ..Dialog::default() }
    }
    /// A question with Cancel and OK (confirm).
    pub fn confirm(title: &str, message: &str, cancel: &str, ok: &str) -> Dialog {
        Dialog { title: title.into(), message: message.into(), buttons: vec![("cancel".into(), cancel.into()), ("ok".into(), ok.into())], cancel: Some(0), ..Dialog::default() }
    }
    /// A question with a line to type (prompt).
    pub fn prompt(title: &str, message: &str, value: &str, cancel: &str, ok: &str) -> Dialog {
        let mut input = Edit::new(value);
        input.select_all();
        Dialog { input: Some(input), ..Dialog::confirm(title, message, cancel, ok) }
    }

    /// The main button's id (Enter).
    pub fn main_id(&self) -> Option<&str> {
        self.buttons.last().map(|(id, _)| id.as_str())
    }
    /// The cancel button's id (Escape).
    pub fn cancel_id(&self) -> Option<&str> {
        self.cancel.and_then(|i| self.buttons.get(i)).map(|(id, _)| id.as_str())
    }

    /// The card's width in `area`: 440, less in a window narrower than that.
    fn width(area: Rect) -> i32 {
        W.min((area.w - 16).max(area.w.min(160)))
    }

    /// The message's lines in the box (wrapped between words).
    fn lines(&self, p: &mut dyn Painter, w: i32) -> Vec<String> {
        let inner = (w - 2 * PAD).max(40) as f32;
        let mut out = Vec::new();
        for (s, e) in edit::wrap(p, &self.message, 13.0, inner) {
            out.push(self.message[s..e].to_string());
        }
        // a page may say a great deal: at most 12 lines, the rest cut
        if out.len() > 12 {
            out.truncate(12);
            out.push("…".into());
        }
        out
    }

    /// The edit with the keyboard: the focused field, else `input`.
    pub fn focused_mut(&mut self) -> Option<&mut Edit> {
        if self.fields.is_empty() {
            self.input.as_mut()
        } else {
            let i = self.focus.min(self.fields.len() - 1);
            self.fields.get_mut(i).map(|(_, e)| e)
        }
    }

    /// Tab (or, `back`, Shift+Tab): the keyboard moves to the next field, round at the ends.
    /// False when there is nothing to move between.
    pub fn focus_step(&mut self, back: bool) -> bool {
        let n = self.fields.len();
        if n < 2 {
            return false;
        }
        let at = self.focus.min(n - 1);
        self.focus = if back { (at + n - 1) % n } else { (at + 1) % n };
        self.fields[self.focus].1.select_all();
        true
    }

    /// Turns tick `i`; its new state (None: no such tick). A round choice is chosen (and the
    /// others of its group not); chosen again it stays.
    pub fn toggle(&mut self, i: usize) -> Option<bool> {
        let id = self.ticks.get(i)?.0.clone();
        if let Some(group) = radio_group(&id) {
            for (j, t) in self.ticks.iter_mut().enumerate() {
                if radio_group(&t.0) == Some(group) {
                    t.2 = j == i;
                }
            }
            return Some(true);
        }
        let t = self.ticks.get_mut(i)?;
        t.2 = !t.2;
        Some(t.2)
    }

    /// What was typed in each field, in order.
    pub fn texts(&self) -> Vec<String> {
        self.fields.iter().map(|(_, e)| e.text.clone()).collect()
    }

    /// Each tick's (id, ticked).
    pub fn tick_states(&self) -> Vec<(String, bool)> {
        self.ticks.iter().map(|(id, _, on)| (id.clone(), *on)).collect()
    }

    /// Where the box, its lines to type, its ticks and its buttons are in `area`. The box grows to
    /// fit what it holds; a window too low for it gets the labels beside the lines (a tighter
    /// pitch), and the box lifted so its buttons stay in the window.
    pub fn layout(&self, p: &mut dyn Painter, area: Rect) -> DialogLayout {
        let w = Self::width(area);
        let lines = self.lines(p, w).len() as i32;
        let head = PAD + 30 + lines * 22;
        let line_h = 34;
        // many ticks in a low window: two to a row
        let tick_rows = |compact: bool| if compact && self.ticks.len() > 4 { self.ticks.len().div_ceil(2) } else { self.ticks.len() } as i32;
        let full = |compact: bool| {
            let mut h = head;
            if self.input.is_some() {
                h += 40;
            }
            h += self.fields.len() as i32 * if compact { line_h + 6 } else { 18 + line_h + 8 };
            h += tick_rows(compact) * TICK_H;
            h + BUTTON_H + 2 * PAD
        };
        let compact = full(false) > area.h - 8;
        let h = full(compact);
        let two = tick_rows(compact) < self.ticks.len() as i32;
        let x = area.x + (area.w - w) / 2;
        let y = (area.y + self.top.max(8)).min(area.bottom() - h).max(area.y);
        let card = Rect::new(x, y, w, h);
        let inner = w - 2 * PAD;
        let mut cy = y + head + 4;
        let input = self.input.as_ref().map(|_| {
            let r = Rect::new(x + PAD, cy, inner, line_h);
            cy += 40;
            r
        });
        let mut fields = Vec::new();
        for _ in &self.fields {
            if compact {
                let lw = (inner / 3).max(40);
                fields.push((Rect::new(x + PAD, cy, lw, line_h), Rect::new(x + PAD + lw + 6, cy, (inner - lw - 6).max(20), line_h)));
                cy += line_h + 6;
            } else {
                fields.push((Rect::new(x + PAD, cy, inner, 18), Rect::new(x + PAD, cy + 18, inner, line_h)));
                cy += 18 + line_h + 8;
            }
        }
        let mut ticks = Vec::new();
        if two {
            let half = (inner - 8) / 2;
            let rows = tick_rows(compact) as usize;
            for i in 0..self.ticks.len() {
                let (col, row) = (i / rows, i % rows);
                ticks.push(Rect::new(x + PAD + col as i32 * (half + 8), cy + row as i32 * TICK_H, half, TICK_H));
            }
        } else {
            for _ in &self.ticks {
                ticks.push(Rect::new(x + PAD, cy, inner, TICK_H));
                cy += TICK_H;
            }
        }
        let mut buttons = Vec::new();
        let n = self.buttons.len() as i32;
        // a window too narrow for them all: each gets an equal share
        let cap = if n > 0 { ((inner - 8 * (n - 1)) / n).max(20) } else { inner };
        let mut bx = card.right() - PAD;
        for (_, words) in self.buttons.iter().rev() {
            let bw = (p.width(words, 13.0, false) as i32 + 32).max(84).min(cap.max(20));
            bx -= bw;
            buttons.push(Rect::new(bx, card.bottom() - PAD - BUTTON_H, bw, BUTTON_H));
            bx -= 8;
        }
        buttons.reverse();
        DialogLayout { card, input, fields, ticks, buttons }
    }

    /// Where the box, its line to type and its buttons are in `area`.
    pub fn places(&self, p: &mut dyn Painter, area: Rect) -> (Rect, Option<Rect>, Vec<Rect>) {
        let l = self.layout(p, area);
        (l.card, l.input, l.buttons)
    }

    /// The button at (x, y), if any.
    pub fn hit(&self, p: &mut dyn Painter, area: Rect, x: i32, y: i32) -> Option<String> {
        match self.hit_part(p, area, x, y) {
            Some(DialogHit::Button(id)) => Some(id),
            _ => None,
        }
    }

    /// What is at (x, y): a button, the line of `input`, a field, a tick box.
    pub fn hit_part(&self, p: &mut dyn Painter, area: Rect, x: i32, y: i32) -> Option<DialogHit> {
        let l = self.layout(p, area);
        if let Some((id, _)) = self.buttons.iter().zip(&l.buttons).find(|(_, r)| r.contains(x, y)) {
            return Some(DialogHit::Button(id.0.clone()));
        }
        if l.input.is_some_and(|r| r.contains(x, y)) {
            return Some(DialogHit::Input);
        }
        if let Some(i) = l.fields.iter().position(|(lab, r)| r.contains(x, y) || lab.contains(x, y)) {
            return Some(DialogHit::Field(i));
        }
        l.ticks.iter().position(|r| r.contains(x, y)).map(DialogHit::Tick)
    }
}

/// Draws an open dialog over the window, the window dimmed behind it; `lit(id)` lights a button.
pub fn draw(p: &mut dyn Painter, d: &Dialog, area: Rect, t: &Theme, phase: f32, lit: &dyn Fn(&str) -> f32) {
    p.fill(area, rgba(0, 0, 0, 70));
    let l = d.layout(p, area);
    let (card, input, buttons) = (l.card, l.input, l.buttons.clone());
    for (g, a) in [(8, 10u8), (5, 18), (2, 28)] {
        let s = Rect::new(card.x - g, card.y - g + 4, card.w + 2 * g, card.h + 2 * g);
        p.round(s, 13.0 + g as f32, &mut |_, _, _| rgba(0, 0, 0, a));
    }
    let (bg, rim) = (Theme::solid(t.menu), rgba(t.rim.0, t.rim.1, t.rim.2, 70));
    p.round(card, 12.0, &mut |_, _, d| if d > -1.2 { rim } else { bg });
    let inner = (card.w - 2 * PAD) as f32;
    let title = fit(p, &d.title, 14.0, true, inner);
    p.text(&title, 15.0, card.x + PAD, card.y + PAD + 16, t.text, false);
    for (i, line) in d.lines(p, card.w).iter().enumerate() {
        p.text(line, 13.0, card.x + PAD, card.y + PAD + 30 + 16 + i as i32 * 22, t.text, false);
    }
    if let (Some(e), Some(r)) = (&d.input, input) {
        edit::draw_in(p, e, r, 10, true, d.fields.is_empty(), phase, "", t);
    }
    let focus = d.focus.min(d.fields.len().saturating_sub(1));
    for (i, ((label, e), (lab, r))) in d.fields.iter().zip(&l.fields).enumerate() {
        let words = fit(p, label, 13.0, false, lab.w as f32);
        p.text(&words, 13.0, lab.x, lab.y + (lab.h as f32 / 2.0 + 13.0 * 0.42).round() as i32, t.text, false);
        edit::draw_in(p, e, *r, 10, true, i == focus, phase, "", t);
    }
    for ((id, words, on), r) in d.ticks.iter().zip(&l.ticks) {
        let b = Rect::new(r.x, r.y + (r.h - 18) / 2, 18, 18);
        let (fill, edge) = if *on { (rgba(t.accent.0, t.accent.1, t.accent.2, 255), rgba(t.accent.0, t.accent.1, t.accent.2, 255)) } else { (rgba(t.field.0, t.field.1, t.field.2, t.field_a.max(60)), rgba(t.rim.0, t.rim.1, t.rim.2, 140)) };
        if radio_group(id).is_some() {
            // a round choice: a ring, a dot in it when chosen
            p.round(b, 9.0, &mut |_, _, dd| if dd > -1.4 { edge } else { rgba(t.field.0, t.field.1, t.field.2, t.field_a.max(60)) });
            if *on {
                p.round(Rect::new(b.x + 5, b.y + 5, 8, 8), 4.0, &mut |_, _, _| fill);
            }
        } else {
            p.round(b, 4.0, &mut |_, _, dd| if dd > -1.4 { edge } else { fill });
        }
        if *on && radio_group(id).is_none() {
            // the tick: two short strokes made of small squares
            for k in 0..4 {
                p.fill(Rect::new(b.x + 3 + k, b.y + 8 + k, 2, 2), rgba(255, 255, 255, 255));
            }
            for k in 0..7 {
                p.fill(Rect::new(b.x + 6 + k, b.y + 11 - k, 2, 2), rgba(255, 255, 255, 255));
            }
        }
        let words = fit(p, words, 13.0, false, (r.w - 28) as f32);
        p.text(&words, 13.0, r.x + 28, r.y + (r.h as f32 / 2.0 + 13.0 * 0.42).round() as i32, t.text, false);
    }
    let last = d.buttons.len().saturating_sub(1);
    for (i, ((id, words), r)) in d.buttons.iter().zip(buttons).enumerate() {
        let k = lit(id).min(1.2);
        let main = i == last;
        let (fill, ink) = if main { (rgba(t.accent.0, t.accent.1, t.accent.2, 255), (255, 255, 255)) } else { (t.lit((20.0 + 30.0 * k) as u8), t.text) };
        let edge = if main { fill } else { rgba(t.rim.0, t.rim.1, t.rim.2, 90) };
        p.round(r, r.h as f32 / 2.0, &mut |_, _, dd| if dd > -1.2 { edge } else { fill });
        if main && k > 0.01 {
            p.round(r, r.h as f32 / 2.0, &mut |_, _, _| rgba(255, 255, 255, (40.0 * k) as u8));
        }
        let w = p.width(words, 13.0, false) as i32;
        p.text(words, 13.0, r.x + (r.w - w) / 2, r.y + (r.h as f32 / 2.0 + 13.0 * 0.42).round() as i32, ink, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A painter whose letters are 8 px wide.
    struct Mono;
    impl Painter for Mono {
        fn fill(&mut self, _: Rect, _: u32) {}
        fn round(&mut self, _: Rect, _: f32, _: &mut dyn FnMut(i32, i32, f32) -> u32) {}
        fn glass(&mut self, _: Rect, _: f32, _: f32, _: f32) {}
        fn text(&mut self, s: &str, size: f32, _: i32, _: i32, _: (u8, u8, u8), b: bool) -> f32 {
            self.width(s, size, b)
        }
        fn width(&mut self, s: &str, _: f32, _: bool) -> f32 {
            s.chars().count() as f32 * 8.0
        }
        fn icon(&mut self, _: &str, _: i32, _: i32, _: (u8, u8, u8)) {}
    }

    #[test]
    fn a_page_asks_and_the_buttons_answer() {
        let mut p = Mono;
        let area = Rect::new(0, 0, 1100, 720);
        let d = Dialog { top: 84, ..Dialog::confirm("th.wikipedia.org บอกว่า", "ออกจากหน้านี้ไหม", "ยกเลิก", "ตกลง") };
        let (card, input, b) = d.places(&mut p, area);
        assert_eq!((card.x, card.y, card.w), (330, 84, 440), "top middle, under the toolbar");
        assert!(input.is_none());
        assert!(b[0].right() < b[1].x && b[1].right() == card.right() - 22, "cancel, then OK at the right");
        assert_eq!(d.hit(&mut p, area, b[1].x + 5, b[1].y + 5).as_deref(), Some("ok"));
        assert_eq!(d.hit(&mut p, area, card.x + 5, card.y + 5), None);
        assert_eq!((d.main_id(), d.cancel_id()), (Some("ok"), Some("cancel")), "Enter: OK; Escape: cancel");
        let q = Dialog::prompt("a", "ชื่อ?", "ไผ่", "ยกเลิก", "ตกลง");
        assert_eq!(q.input.as_ref().unwrap().selection(), Some((0, "ไผ่".len())), "the value chosen, to type over");
        let (_, input, _) = q.places(&mut p, area);
        assert!(input.is_some());
        assert_eq!(Dialog::alert("a", "b", "ตกลง").cancel_id(), Some("ok"), "an alert: Escape closes it too");
    }

    fn find_window(n: usize) -> Dialog {
        Dialog {
            title: "แทนที่".into(),
            fields: (0..n).map(|i| (format!("ช่อง {i}"), Edit::new(format!("v{i}")))).collect(),
            ticks: vec![("case".into(), "ตรงตัวพิมพ์ใหญ่เล็ก".into(), false), ("word".into(), "ทั้งคำเท่านั้น".into(), true)],
            buttons: vec![("cancel".into(), "ยกเลิก".into()), ("go".into(), "แทนที่".into())],
            cancel: Some(0),
            ..Dialog::default()
        }
    }

    #[test]
    fn fields_and_ticks_lie_one_under_another_and_the_box_grows() {
        let mut p = Mono;
        let area = Rect::new(0, 0, 1100, 720);
        let l = find_window(2).layout(&mut p, area);
        assert_eq!(l.fields.len(), 2);
        assert!(l.fields[0].0.bottom() <= l.fields[0].1.y && l.fields[0].1.bottom() <= l.fields[1].0.y, "label, box, next label");
        assert!(l.fields[1].1.bottom() <= l.ticks[0].y && l.ticks[0].bottom() <= l.ticks[1].y && l.ticks[1].bottom() <= l.buttons[0].y);
        let small = find_window(1).layout(&mut p, area).card.h;
        let big = find_window(3).layout(&mut p, area).card.h;
        assert!(big > small, "more fields, a taller box");
        // no fields and no ticks: as it always was
        let plain = Dialog::confirm("a", "b", "ยกเลิก", "ตกลง").layout(&mut p, area);
        assert!(plain.fields.is_empty() && plain.ticks.is_empty() && plain.input.is_none());
    }

    #[test]
    fn tab_moves_between_fields_and_clicks_focus_and_turn() {
        let mut p = Mono;
        let area = Rect::new(0, 0, 1100, 720);
        let mut d = find_window(3);
        assert!(d.focus_step(false) && d.focus == 1);
        assert_eq!(d.fields[1].1.selection(), Some((0, 2)), "the words chosen to type over");
        assert!(d.focus_step(true) && d.focus == 0);
        assert!(d.focus_step(true) && d.focus == 2, "round at the start");
        assert!(d.focus_step(false) && d.focus == 0, "round at the end");
        d.focused_mut().unwrap().text = "x".into();
        assert_eq!(d.texts(), ["x", "v1", "v2"]);
        let l = d.layout(&mut p, area);
        let at = |r: Rect| (r.x + 3, r.y + 3);
        let (x, y) = at(l.fields[2].1);
        assert_eq!(d.hit_part(&mut p, area, x, y), Some(DialogHit::Field(2)));
        let (x, y) = at(l.fields[1].0);
        assert_eq!(d.hit_part(&mut p, area, x, y), Some(DialogHit::Field(1)), "its label too");
        let (x, y) = at(l.ticks[0]);
        assert_eq!(d.hit_part(&mut p, area, x, y), Some(DialogHit::Tick(0)));
        assert_eq!(d.toggle(0), Some(true));
        assert_eq!(d.toggle(1), Some(false));
        assert_eq!(d.toggle(9), None);
        assert_eq!(d.tick_states(), [("case".to_string(), true), ("word".to_string(), false)]);
        let (x, y) = at(l.buttons[1]);
        assert_eq!(d.hit(&mut p, area, x, y).as_deref(), Some("go"));
        // one field or none: Tab has nowhere to go
        assert!(!find_window(1).focus_step(false) && !find_window(0).focus_step(true));
        // a prompt keeps its line and its keyboard
        let mut q = Dialog::prompt("a", "b", "c", "ยกเลิก", "ตกลง");
        assert!(q.focused_mut().is_some());
        let r = q.layout(&mut p, area).input.unwrap();
        assert_eq!(q.hit_part(&mut p, area, r.x + 2, r.y + 2), Some(DialogHit::Input));
    }

    #[test]
    fn a_small_window_and_many_fields_stay_inside() {
        let mut p = Mono;
        for (w, h, n) in [(300, 400, 2), (1100, 300, 2), (200, 200, 0), (1100, 700, 10), (120, 120, 3)] {
            let area = Rect::new(0, 0, w, h);
            let mut d = find_window(n);
            d.top = 84;
            d.message = "คำอธิบายยาวมาก ".repeat(20);
            let l = d.layout(&mut p, area);
            assert!(l.card.x >= 0 && l.card.right() <= w, "{w}x{h}x{n}: inside across: {:?}", l.card);
            assert!(l.card.y >= 0, "{w}x{h}x{n}");
            assert!(l.card.bottom() <= h || l.card.y == 0, "{w}x{h}x{n}: inside down, or at the top and the window is lower than any box: {:?}", l.card);
            for b in &l.buttons {
                assert!(b.x >= l.card.x && b.right() <= l.card.right(), "buttons in the box");
            }
            // drawing does not panic with long labels
            d.fields.iter_mut().for_each(|f| f.0 = "ป้ายยาวมาก ".repeat(30));
            draw(&mut p, &d, area, &Theme::PHAI, 0.0, &|_| 0.0);
        }
        // many fields in a window that holds them: the tighter pitch keeps the buttons in view
        let area = Rect::new(0, 0, 1100, 720);
        let l = find_window(10).layout(&mut p, area);
        assert!(l.card.bottom() <= 720 && l.buttons[0].bottom() <= 720);
    }

    #[test]
    fn round_choices_take_the_choice_from_their_group_and_many_go_two_to_a_row() {
        let mut p = Mono;
        let mut d = Dialog { ticks: vec![("look=red".into(), "แดง".into(), true), ("look=yellow".into(), "เหลือง".into(), false), ("look=green".into(), "เขียว".into(), false), ("stop".into(), "หยุด".into(), false)], ..Dialog::confirm("a", "b", "ยกเลิก", "ตกลง") };
        assert_eq!(d.toggle(1), Some(true));
        assert_eq!(d.tick_states().iter().filter(|t| t.1).count(), 1, "one of the group");
        assert_eq!(radio(&d.tick_states(), "look"), Some("yellow"));
        assert_eq!(d.toggle(1), Some(true), "chosen again, it stays");
        assert_eq!(d.toggle(3), Some(true), "a tick box beside them turns on its own");
        assert_eq!(radio(&d.tick_states(), "look"), Some("yellow"));
        assert_eq!(d.toggle(3), Some(false));
        assert_eq!((radio_group("look=red"), radio_group("stop")), (Some("look"), None));
        assert_eq!(radio(&d.tick_states(), "other"), None);
        // sixteen choices in a low window: two to a row, all inside
        d.ticks = (0..16).map(|i| (format!("p={i}"), format!("ข้อ {i}"), i == 0)).collect();
        for h in [900, 560, 420] {
            let area = Rect::new(0, 0, 1100, h);
            let l = d.layout(&mut p, area);
            assert!(l.card.bottom() <= h || l.card.y == 0, "{h}: {:?}", l.card);
            assert!(l.ticks.iter().all(|r| r.x >= l.card.x && r.right() <= l.card.right() && r.bottom() <= l.buttons[0].y), "{h}");
            let (x, y) = (l.ticks[15].x + 3, l.ticks[15].y + 3);
            assert_eq!(d.hit_part(&mut p, area, x, y), Some(DialogHit::Tick(15)));
            draw(&mut p, &d, area, &Theme::PHAI, 0.0, &|_| 0.0);
        }
        assert!(d.layout(&mut p, Rect::new(0, 0, 1100, 420)).ticks[8].y == d.layout(&mut p, Rect::new(0, 0, 1100, 420)).ticks[0].y, "the ninth beside the first");
    }
}
