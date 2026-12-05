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
}

const W: i32 = 440;
const PAD: i32 = 22;
const BUTTON_H: i32 = 34;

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

    /// The message's lines in the box (wrapped between words).
    fn lines(&self, p: &mut dyn Painter) -> Vec<String> {
        let inner = (W - 2 * PAD) as f32;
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

    /// Where the box, its line to type and its buttons are in `area`.
    pub fn places(&self, p: &mut dyn Painter, area: Rect) -> (Rect, Option<Rect>, Vec<Rect>) {
        let lines = self.lines(p).len() as i32;
        let mut h = PAD + 22 + 8 + lines * 22 + PAD;
        if self.input.is_some() {
            h += 40;
        }
        h += BUTTON_H + PAD;
        let x = area.x + (area.w - W) / 2;
        let y = area.y + self.top.max(8);
        let card = Rect::new(x, y, W, h);
        let input = self.input.as_ref().map(|_| Rect::new(x + PAD, y + PAD + 30 + lines * 22 + 4, W - 2 * PAD, 34));
        let mut buttons = Vec::new();
        let mut bx = card.right() - PAD;
        for (_, words) in self.buttons.iter().rev() {
            let bw = (p.width(words, 13.0, false) as i32 + 32).max(84);
            bx -= bw;
            buttons.push(Rect::new(bx, card.bottom() - PAD - BUTTON_H, bw, BUTTON_H));
            bx -= 8;
        }
        buttons.reverse();
        (card, input, buttons)
    }

    /// The button at (x, y), if any.
    pub fn hit(&self, p: &mut dyn Painter, area: Rect, x: i32, y: i32) -> Option<String> {
        let (_, _, buttons) = self.places(p, area);
        self.buttons.iter().zip(buttons).find(|(_, r)| r.contains(x, y)).map(|((id, _), _)| id.clone())
    }
}

/// Draws an open dialog over the window, the window dimmed behind it; `lit(id)` lights a button.
pub fn draw(p: &mut dyn Painter, d: &Dialog, area: Rect, t: &Theme, phase: f32, lit: &dyn Fn(&str) -> f32) {
    p.fill(area, rgba(0, 0, 0, 70));
    let (card, input, buttons) = d.places(p, area);
    for (g, a) in [(8, 10u8), (5, 18), (2, 28)] {
        let s = Rect::new(card.x - g, card.y - g + 4, card.w + 2 * g, card.h + 2 * g);
        p.round(s, 13.0 + g as f32, &mut |_, _, _| rgba(0, 0, 0, a));
    }
    let (bg, rim) = (Theme::solid(t.menu), rgba(t.rim.0, t.rim.1, t.rim.2, 70));
    p.round(card, 12.0, &mut |_, _, d| if d > -1.2 { rim } else { bg });
    let title = fit(p, &d.title, 14.0, true, (W - 2 * PAD) as f32);
    p.text(&title, 15.0, card.x + PAD, card.y + PAD + 16, t.text, false);
    for (i, l) in d.lines(p).iter().enumerate() {
        p.text(l, 13.0, card.x + PAD, card.y + PAD + 30 + 16 + i as i32 * 22, t.text, false);
    }
    if let (Some(e), Some(r)) = (&d.input, input) {
        edit::draw_in(p, e, r, 10, true, true, phase, "", t);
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
}
