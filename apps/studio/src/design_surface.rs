//! The design surface as a control (docs/studio-on-linux.md, step 4): what the Form Designer's middle shows and
//! what the pointer and the keys do there - drawn into the rectangle its form gives it ([`design_view`]), the
//! decisions [`design`]'s. Shaped as a control drawn and driven by a library of its own (phai-surface's `Own`:
//! drawn, pressed, dragged, let go, keys, letters, the wheel, the clipboard's words given back), so a drawn form
//! hosts it as it hosts phai-editor's code editor; its words (`text`) are the form being designed, as a `.phf`.
//!
//! Its owner (form_designer.rs) asks it what changed after each thing it did ([`Surface::take_changed`]): the
//! choice or the form, for Properties and the status bar.
//!
//! [`design_view`]: crate::design_view
//! [`design`]: crate::design

use std::path::PathBuf;

use phai_form::FormFile;
use phai_surface::{Painter, Rect};

use crate::design::{Design, Drag, KeyDid};
use crate::design_view::{self, View};

/// What a press, a drag, a key or the wheel did, for the control's host.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Did {
    /// It was the surface's: nothing else hears it.
    pub took: bool,
    /// The form or the choice changed: Properties and the status bar ask again.
    pub changed: bool,
    /// Words for the clipboard.
    pub copy: Option<String>,
    /// It wants the clipboard's words ([`Surface::paste`]).
    pub paste: bool,
}

/// The design surface: the form being designed, how it is shown, and what the pointer is doing.
pub struct Surface {
    pub design: Design,
    pub view: View,
    /// The form's file, once it has one.
    pub path: Option<PathBuf>,
    /// Where it was last drawn (the pointer's places are in the same pixels).
    area: Rect,
    /// The choice and the form when the host last asked: what changes is told.
    seen: (Option<usize>, Vec<usize>, usize, bool),
    changed: bool,
}

impl Surface {
    pub fn new(form: FormFile, path: Option<PathBuf>) -> Surface {
        Surface { design: Design::new(form), view: View::default(), path, area: Rect::new(0, 0, 0, 0), seen: (None, Vec::new(), 0, false), changed: true }
    }

    /// A form read from `path`: an older Studio's too (what it lacks is the default).
    pub fn open(path: PathBuf) -> Result<Surface, String> {
        let src = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let f = FormFile::parse(&src).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Surface::new(f, Some(path)))
    }

    /// The choice or the form changed since last asked (then forgets it).
    pub fn take_changed(&mut self) -> bool {
        let now = (self.design.selected, self.design.also.clone(), self.design.steps().0, self.design.dirty);
        let changed = self.changed || now != self.seen;
        self.seen = now;
        self.changed = false;
        changed
    }

    fn did(&mut self, took: bool) -> Did {
        let now = (self.design.selected, self.design.also.clone(), self.design.steps().0, self.design.dirty);
        Did { took, changed: now != self.seen || self.changed, copy: None, paste: false }
    }

    pub fn draw(&mut self, p: &mut dyn Painter, r: Rect) {
        self.area = r;
        self.view = self.view.kept_in(&self.design, r);
        design_view::draw(p, r, &self.design, &self.view);
    }

    /// The pointer pressed at (x, y) in `r` (the painter's pixels): a tool drawn, a control chosen and
    /// taken to move or size, a band begun; Shift adds a control to the choice or takes it out (as
    /// Visual Studio's designer takes Shift or Ctrl).
    pub fn press(&mut self, r: Rect, x: i32, y: i32, clicks: u32, shift: bool) -> Did {
        self.area = r;
        let p = self.view.to_form(r, x, y);
        // a chip of the component tray
        if let Some(i) = design_view::tray_hit(&self.design, p) {
            if shift {
                self.design.toggle(i);
            } else {
                self.design.select(Some(i));
            }
            return self.did(true);
        }
        let _ = clicks;
        self.design.press(p, shift, self.view.reach());
        self.did(true)
    }

    pub fn drag(&mut self, r: Rect, x: i32, y: i32) -> Did {
        self.area = r;
        if self.design.drag == Drag::None {
            return Did::default();
        }
        self.design.drag_to(self.view.to_form(r, x, y));
        Did { took: true, changed: true, ..Did::default() }
    }

    pub fn release(&mut self) -> Did {
        let was = self.design.drag != Drag::None;
        self.design.release();
        self.changed |= was;
        self.did(was)
    }

    /// A key while the surface has the keyboard (Windows' virtual-key codes).
    pub fn key(&mut self, vk: u16, ctrl: bool, shift: bool) -> Did {
        let KeyDid { took, copy, paste } = self.design.key(vk, ctrl, shift);
        // Ctrl with + and - (and the wheel): the zoom
        let zoom = match (vk, ctrl) {
            (0xBB | 0x6B, true) => 1,
            (0xBD | 0x6D, true) => -1,
            (0x30 | 0x60, true) => 0,
            _ => 9,
        };
        if zoom != 9 {
            self.view = self.view.zoomed(zoom);
            return Did { took: true, changed: true, ..Did::default() };
        }
        let mut d = self.did(took);
        d.copy = copy;
        d.paste = paste;
        d
    }

    /// The wheel: `lines` down (up when negative); Ctrl: zoom.
    pub fn wheel(&mut self, lines: i32, ctrl: bool) -> Did {
        if ctrl {
            self.view = self.view.zoomed(if lines < 0 { 1 } else { -1 });
        } else {
            self.view.scroll.1 += lines * 16;
            self.view = self.view.kept_in(&self.design, self.area);
        }
        Did { took: true, changed: false, ..Did::default() }
    }

    /// The clipboard's words, after it asked for them.
    pub fn paste(&mut self, s: &str) -> Did {
        let took = self.design.paste(s);
        self.did(took)
    }

    /// The form being designed as its file says it.
    pub fn text(&self) -> String {
        self.design.form.to_toml()
    }

    /// Another form's words: designed from now (nothing to undo past it); words that are no form change nothing.
    pub fn set_text(&mut self, s: &str) -> bool {
        match FormFile::parse(s) {
            Ok(f) => {
                let path = self.path.take();
                *self = Surface::new(f, path);
                true
            }
            Err(_) => false,
        }
    }

    /// Saved to `path` (its own when none): the `.phf` written, then its code as `--gen` writes it (`_ui.rs`
    /// beside it, `os/<name>_ui.rs` when the project has `os/`, its `.rs` when there is none yet). What was
    /// written, or why not.
    pub fn save(&mut self, path: Option<PathBuf>) -> Result<Vec<PathBuf>, String> {
        let path = path.or_else(|| self.path.clone()).ok_or_else(|| "no file".to_string())?;
        if let Some((message, _)) = self.design.form.check().into_iter().next() {
            return Err(message);
        }
        std::fs::write(&path, self.design.form.to_toml()).map_err(|e| format!("{}: {e}", path.display()))?;
        let out = crate::gen::run(std::slice::from_ref(&path), false);
        if let Some((_, e)) = out.failed.first() {
            return Err(e.clone());
        }
        self.path = Some(path.clone());
        self.design.dirty = false;
        self.changed = true;
        let mut written = vec![path];
        written.extend(out.written);
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use phai_form::Kind;

    #[test]
    fn the_steps_a_person_takes_on_the_surface() {
        let mut s = Surface::new(FormFile::new("MainWindow"), None);
        let r = Rect::new(0, 0, 900, 700);
        s.view = View::default();
        let at = |s: &Surface, p: (i32, i32)| s.view.to_screen(r, p);
        // a Button from the Toolbox, dropped with a click
        s.design.tool = Some(Kind::Button);
        let (x, y) = at(&s, (24, 24));
        assert!(s.press(r, x, y, 1, false).took);
        assert!(s.release().changed);
        assert_eq!(s.design.form.control[0].rect(), [24, 24, 75, 23]);
        // moved
        let (x, y) = at(&s, (30, 30));
        s.press(r, x, y, 1, false);
        let (x2, y2) = at(&s, (70, 50));
        s.drag(r, x2, y2);
        s.release();
        assert_eq!(s.design.form.control[0].rect()[..2], [64, 44]);
        // sized by the bottom-right handle at 200 %
        s.view.zoom = 200;
        let [bx, by, bw, bh] = s.design.form.control[0].rect();
        let (x, y) = at(&s, (bx + bw, by + bh));
        s.press(r, x, y, 1, false);
        let (x2, y2) = at(&s, (bx + bw + 21, by + bh + 7));
        s.drag(r, x2, y2);
        s.release();
        assert_eq!(s.design.form.control[0].rect(), [64, 44, 96, 32]);
        // its words in Properties
        crate::design_props::apply(&mut s.design, "text", "บันทึก").unwrap();
        assert!(s.take_changed());
        assert!(!s.take_changed());
        assert!(s.text().contains("บันทึก"));
        // Ctrl+Z three times: the text, the size, the move
        for _ in 0..3 {
            s.key(0x5A, true, false);
        }
        assert_eq!(s.design.form.control[0].rect(), [24, 24, 75, 23]);
        // Ctrl+= zooms
        s.key(0xBB, true, false);
        assert_eq!(s.view.zoom, 250);
    }

    #[test]
    fn saved_it_writes_the_form_and_its_code() {
        let dir = std::env::temp_dir().join(format!("phai-design-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"saved\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nphai-ui = { path = \"../phai-ui\" }\n").unwrap();
        std::fs::write(dir.join("src").join("main.rs"), "fn main() {}\n").unwrap();
        let path = dir.join("src").join("main_window.phf");
        let mut s = Surface::new(FormFile::new("MainWindow"), Some(path.clone()));
        s.design.add(Kind::Button, [10, 10, 75, 23]);
        crate::design_props::apply(&mut s.design, "text", "ตกลง").unwrap();
        let wrote = s.save(None).unwrap();
        assert!(wrote.iter().any(|p| p.ends_with("main_window_ui.rs")), "{wrote:?}");
        assert!(!s.design.dirty);
        let back = FormFile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back.control[0].text.as_deref(), Some("ตกลง"));
        let ui = std::fs::read_to_string(dir.join("src").join("main_window_ui.rs")).unwrap();
        assert!(ui.contains("button1"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
