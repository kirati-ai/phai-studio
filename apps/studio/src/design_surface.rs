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
    /// A tool dragged from the Toolbox over it: where its control would land (the form's pixels).
    ghost: Option<[i32; 4]>,
}

impl Surface {
    pub fn new(form: FormFile, path: Option<PathBuf>) -> Surface {
        Surface { design: Design::new(form), view: View::default(), path, area: Rect::new(0, 0, 0, 0), seen: (None, Vec::new(), 0, false), changed: true, ghost: None }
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
        if let Some(g) = self.ghost {
            design_view::draw_ghost(p, r, &self.view, g);
        }
    }

    /// The Toolbox's tool named `what` (its words as the Toolbox shows them, Thai or English); None: no tool.
    pub fn tool_named(what: &str) -> Option<phai_form::Kind> {
        phai_form::Kind::ALL.iter().copied().find(|k| crate::tools::kind_label(*k) == what || k.name() == what)
    }

    /// Where a control of `kind` dropped at (x, y) lands: its default size, its corner at the point (snapped to the
    /// grid as one drawn), kept on the form.
    fn landing(&self, r: Rect, kind: phai_form::Kind, x: i32, y: i32) -> [i32; 4] {
        let (fx, fy) = self.view.to_form(r, x, y);
        let size = self.design.form.form.size;
        let (w, h) = kind.default_size();
        [self.design.snap(fx).clamp(0, (size[0] - w).max(0)), self.design.snap(fy).clamp(0, (size[1] - h).max(0)), w, h]
    }

    /// A tool of the Toolbox dragged over it (`what`: its words): where it would land shown. True: drawn again.
    pub fn drop_over(&mut self, r: Rect, x: i32, y: i32, what: &str) -> bool {
        let ghost = Self::tool_named(what).map(|k| self.landing(r, k, x, y));
        let again = ghost != self.ghost;
        self.ghost = ghost;
        again
    }

    pub fn drop_left(&mut self) {
        self.ghost = None;
    }

    /// A tool of the Toolbox let go over it: its control put there, chosen (one step to undo). Words that name no
    /// tool (a row of another list) do nothing.
    pub fn dropped(&mut self, r: Rect, x: i32, y: i32, what: &str) -> Did {
        self.ghost = None;
        self.area = r;
        let Some(kind) = Self::tool_named(what) else { return Did::default() };
        let at = self.landing(r, kind, x, y);
        self.design.add(kind, at);
        self.design.tool = None;
        self.changed = true;
        self.did(true)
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

    /// Steps as a person takes them, `;` between (for pictures, and to compare what each system saves; places are
    /// the form's, at the zoom as it is): `tool Button` (a kind's name; `tool` alone: the Pointer), `press X Y`
    /// (`press+` with Shift), `drag X Y`, `release`, `key Ctrl+Z` (`Delete`, `Shift+Right`...), `set text บันทึก`
    /// (a property, as Properties sets it), `zoom 200`, `save`. Stops at the first it cannot take, and says why.
    pub fn steps(&mut self, steps: &str) -> Result<(), String> {
        let r = if self.area.w > 0 { self.area } else { Rect::new(0, 0, 900, 700) };
        let num = |w: Option<&str>| w.and_then(|w| w.trim().parse::<i32>().ok());
        for step in steps.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (word, rest) = step.split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((step, ""));
            let mut xy = rest.split_whitespace();
            let place = |s: &Surface, x: Option<i32>, y: Option<i32>| x.zip(y).map(|p| s.view.to_screen(r, p)).ok_or_else(|| format!("{step}: X Y"));
            match word {
                "tool" => {
                    self.design.tool = if rest.is_empty() { None } else { Some(phai_form::Kind::ALL.iter().copied().find(|k| k.name() == rest.to_lowercase() || crate::tools::kind_label(*k).eq_ignore_ascii_case(rest)).ok_or_else(|| format!("{step}: no such kind"))?) };
                }
                "press" | "press+" => {
                    let (x, y) = place(self, num(xy.next()), num(xy.next()))?;
                    self.press(r, x, y, 1, word == "press+");
                }
                "drag" => {
                    let (x, y) = place(self, num(xy.next()), num(xy.next()))?;
                    self.drag(r, x, y);
                }
                "release" => {
                    self.release();
                }
                // a tool dragged from the Toolbox (`over button 40 40`: shown where it would land; `drop button 40 40`)
                "over" | "drop" => {
                    let kind = xy.next().unwrap_or_default().to_string();
                    let (x, y) = place(self, num(xy.next()), num(xy.next()))?;
                    Self::tool_named(&kind).ok_or_else(|| format!("{step}: no such kind"))?;
                    if word == "over" {
                        self.drop_over(r, x, y, &kind);
                    } else {
                        self.dropped(r, x, y, &kind);
                    }
                }
                "key" => {
                    let c = crate::keymap::Combo::parse(rest).ok_or_else(|| format!("{step}: no such key"))?;
                    self.key(c.vk, c.ctrl, c.shift);
                }
                "set" => {
                    let (key, value) = rest.split_once(' ').unwrap_or((rest, ""));
                    crate::design_props::apply(&mut self.design, key, value).map_err(|e| format!("{step}: {e}"))?;
                }
                "zoom" => {
                    let z = num(Some(rest)).filter(|z| crate::design_view::ZOOMS.contains(z)).ok_or_else(|| format!("{step}: a zoom of {:?}", crate::design_view::ZOOMS))?;
                    self.view.zoom = z;
                }
                "save" => {
                    self.save(None)?;
                }
                _ => return Err(format!("{step}: no such step")),
            }
        }
        self.changed = true;
        Ok(())
    }

    /// Zoomed a step in (1), out (-1), or back to 100 % (0).
    pub fn zoom_by(&mut self, step: i32) {
        self.view = self.view.zoomed(step);
        self.changed = true;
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

/// The surface shared by its program (the Form Designer's code: Properties, the menus) and the form that draws
/// it: a drawn form's text area holds this ([`phai_surface::own::Own`]) on Linux. Its program never holds the
/// lock while it calls its window (the window's thread draws with the lock held).
#[derive(Clone)]
pub struct Shared(pub std::sync::Arc<std::sync::Mutex<Surface>>);

impl Shared {
    pub fn new(s: Surface) -> Shared {
        Shared(std::sync::Arc::new(std::sync::Mutex::new(s)))
    }
    /// It, to use: a lock a panic once left is taken back.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, Surface> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn own_did(d: Did) -> phai_surface::own::OwnDid {
    // `changed`: the program hears TextChanged - the choice or the form changed, Properties ask again
    phai_surface::own::OwnDid { took: d.took, changed: d.changed, copy: d.copy, paste: d.paste, tell: None }
}

impl phai_surface::own::Own for Shared {
    fn draw(&mut self, p: &mut dyn Painter, r: Rect, _look: &phai_surface::own::OwnLook) {
        self.lock().draw(p, r);
    }
    fn key(&mut self, _p: &mut dyn Painter, _r: Rect, k: phai_surface::own::OwnKey) -> phai_surface::own::OwnDid {
        if k.alt {
            return phai_surface::own::OwnDid::default();
        }
        own_did(self.lock().key(k.vk, k.ctrl, k.shift))
    }
    fn type_text(&mut self, _p: &mut dyn Painter, _r: Rect, _s: &str) -> phai_surface::own::OwnDid {
        // letters are not the surface's (a control's words are typed in Properties)
        phai_surface::own::OwnDid::default()
    }
    fn press(&mut self, _p: &mut dyn Painter, r: Rect, x: i32, y: i32, clicks: u32, shift: bool) -> phai_surface::own::OwnDid {
        own_did(self.lock().press(r, x, y, clicks, shift))
    }
    fn drag(&mut self, _p: &mut dyn Painter, r: Rect, x: i32, y: i32) -> phai_surface::own::OwnDid {
        own_did(self.lock().drag(r, x, y))
    }
    fn release_did(&mut self) -> phai_surface::own::OwnDid {
        own_did(self.lock().release())
    }
    fn wheel(&mut self, _r: Rect, lines: i32, ctrl: bool) -> phai_surface::own::OwnDid {
        own_did(self.lock().wheel(lines, ctrl))
    }
    fn drop_over(&mut self, _p: &mut dyn Painter, r: Rect, x: i32, y: i32, what: &str) -> bool {
        self.lock().drop_over(r, x, y, what)
    }
    fn drop_left(&mut self) {
        self.lock().drop_left();
    }
    fn dropped(&mut self, _p: &mut dyn Painter, r: Rect, x: i32, y: i32, what: &str) -> phai_surface::own::OwnDid {
        own_did(self.lock().dropped(r, x, y, what))
    }
    fn paste(&mut self, s: &str) -> phai_surface::own::OwnDid {
        own_did(self.lock().paste(s))
    }
    fn text(&self) -> String {
        self.lock().text()
    }
    fn set_text(&mut self, s: &str) {
        self.lock().set_text(s);
    }
    fn selection(&self) -> (usize, usize) {
        (0, 0)
    }
    fn select(&mut self, _a: usize, _b: usize) {}
    fn replace_selection(&mut self, _s: &str) {}
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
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
    fn as_a_drawn_form_s_control_it_tells_what_changed() {
        use phai_surface::own::Own;
        let shared = Shared::new(Surface::new(FormFile::new("MainWindow"), None));
        let mut o: Box<dyn Own> = Box::new(shared.clone());
        let r = Rect::new(0, 0, 900, 700);
        let mut p = crate::design_view::tests::tests_painter();
        shared.lock().design.tool = Some(Kind::Label);
        let (x, y) = shared.lock().view.to_screen(r, (40, 40));
        assert!(o.press(&mut p, r, x, y, 1, false).took);
        o.drag(&mut p, r, x + 80, y + 30);
        assert!(o.release_did().changed, "a control drawn: Properties ask again");
        assert_eq!(shared.lock().design.form.control.len(), 1);
        // Ctrl+C gives the clipboard its words; Ctrl+V asks for them
        let did = o.key(&mut p, r, phai_surface::own::OwnKey { vk: 0x43, ctrl: true, shift: false, alt: false });
        let words = did.copy.expect("copied");
        assert!(o.key(&mut p, r, phai_surface::own::OwnKey { vk: 0x56, ctrl: true, shift: false, alt: false }).paste);
        assert!(o.paste(&words).changed);
        assert_eq!(shared.lock().design.form.control.len(), 2);
        // its words are the form
        assert!(o.text().contains("kind = \"label\""));
    }

    /// A tool dragged from the Toolbox (its row's words, in the language shown, or its kind's name): where it would
    /// land shown as it goes over, the control put there at its default size when let go (one step to undo), kept on
    /// the form near its edge; a row that names no tool (a heading, Pointer) drops nothing.
    #[test]
    fn a_tool_dragged_from_the_toolbox_is_dropped_where_let_go() {
        use phai_surface::own::Own;
        let shared = Shared::new(Surface::new(FormFile::new("MainWindow"), None));
        let mut o: Box<dyn Own> = Box::new(shared.clone());
        let r = Rect::new(0, 0, 900, 700);
        let mut p = crate::design_view::tests::tests_painter();
        let button = crate::tools::kind_label(Kind::Button);
        let (x, y) = shared.lock().view.to_screen(r, (40, 40));
        assert!(o.drop_over(&mut p, r, x, y, button), "shown where it would land");
        assert!(!o.drop_over(&mut p, r, x, y, button), "the same place: not drawn again");
        assert_eq!(shared.lock().ghost, Some([40, 40, 75, 23]));
        o.drop_left();
        assert_eq!(shared.lock().ghost, None);
        assert!(o.dropped(&mut p, r, x, y, button).changed);
        {
            let s = shared.lock();
            assert_eq!(s.design.form.control.len(), 1);
            assert_eq!(s.design.form.control[0].kind, Kind::Button);
            assert_eq!(s.design.form.control[0].rect(), [40, 40, 75, 23]);
            assert_eq!(s.design.selected, Some(0), "chosen: Properties show it");
            assert_eq!(s.ghost, None);
        }
        // by its kind's name, far past the form's corner: kept on it
        let size = shared.lock().design.form.form.size;
        let (x, y) = shared.lock().view.to_screen(r, (size[0] + 50, size[1] + 50));
        assert!(o.dropped(&mut p, r, x, y, "label").changed);
        let [lx, ly, lw, lh] = shared.lock().design.form.control[1].rect();
        assert!(lx + lw <= size[0] && ly + lh <= size[1] && lx >= 0 && ly >= 0, "{:?}", [lx, ly, lw, lh]);
        // not a tool: nothing
        for w in [phai_ui::text::t("Pointer"), "", "Common Controls"] {
            assert!(!o.drop_over(&mut p, r, x, y, w));
            assert!(!o.dropped(&mut p, r, x, y, w).changed);
        }
        assert_eq!(shared.lock().design.form.control.len(), 2);
        // Ctrl+Z: the label gone, then the button
        o.key(&mut p, r, phai_surface::own::OwnKey { vk: 0x5A, ctrl: true, shift: false, alt: false });
        assert_eq!(shared.lock().design.form.control.len(), 1);
    }

    #[test]
    fn steps_as_a_person_takes_them() {
        let mut s = Surface::new(FormFile::new("MainWindow"), None);
        s.steps("tool button; press 24 24; release; press 30 30; drag 70 50; release; set text บันทึก; zoom 200; key Ctrl+Z").unwrap();
        assert_eq!(s.design.form.control[0].rect()[..2], [64, 44]);
        assert_eq!(s.design.form.control[0].text.as_deref(), Some("Button"), "Ctrl+Z took the words back");
        assert_eq!(s.view.zoom, 200);
        assert!(s.steps("fly 1 2").is_err());
        assert!(s.steps("press 1").is_err());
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
