//! The design surface's decisions, the same on every system (docs/studio-on-linux.md, step 4): what is
//! chosen, what a press, a drag, a release or a key does to the form being designed, where it snaps, and
//! the steps back and forward. Nothing here paints or takes the mouse: a surface (`design_view.rs` on a
//! drawn form; canvas.rs keeps Windows' GDI one for now) asks this what to do and draws what it says.
//!
//! Lifted from canvas.rs and ide.rs (the Windows designer): the same handles and their order, the same
//! snapping to the grid and to other controls' edges (`phai_form::arrange::snaplines`), the same
//! creating, moving, sizing, band choosing, arrows, Shift+arrows, Ctrl+arrows to the next line,
//! Delete, the clipboard's words (`arrange::to_clipboard`), Bring to front's order. What a drawn
//! surface needs that Windows had from its windows is worked out here: where each control is (docked
//! ones too), which is under a point.
//!
//! What it bears (it is written for these):
//! - 500 controls and more: a press, a move and a key look at each control once (no work that grows as
//!   the square of the count); a new control's id is found with one set, not by asking each name in turn.
//! - Controls inside controls (a panel in a tab page in a split container): the one under a point is the
//!   smallest that holds it, so what is inside is chosen, not its container; moving a container moves
//!   what lies in it; a tab control shows one page at a time, the others' controls are not there.
//! - A control dragged off the form: it keeps `KEEP` pixels inside, so it can always be taken back.
//! - Steps back: each keeps only what changed (the controls that moved, a run of controls added or taken
//!   away, the form's own settings when they changed), so 1,000 steps on 500 controls cost what those
//!   1,000 changes are, not 1,000 copies of the form. At most [`MOST_STEPS`] are kept.
//! - Zoom and right-to-left are the surface's (it turns its points into the form's before asking).

use std::collections::{HashMap, HashSet};

use phai_form::{Control, FormFile, Kind};

/// The handles' size, design pixels (canvas.rs's HANDLE).
pub const HANDLE: i32 = 7;
/// How much of a control stays on the form when it is dragged off: enough to take it back.
pub const KEEP: i32 = 8;
/// The steps back kept; older ones go.
pub const MOST_STEPS: usize = 10_000;
/// The margin snaplines keep from the form's edges (Windows' spacing).
pub const MARGIN: i32 = phai_design::metrics::MARGIN;
/// A tab control's row of tabs, design pixels: a press there shows that page.
pub const TAB_STRIP: i32 = 24;

/// What a drag is doing (canvas.rs's `Drag`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Drag {
    None,
    /// A control of `kind` drawn from the toolbox.
    Create { kind: Kind, from: (i32, i32), to: (i32, i32) },
    /// Every chosen control moving together, `d` from where they were (`Design::group`).
    Move { from: (i32, i32), d: (i32, i32) },
    /// A rectangle drawn on empty form: what it touches is chosen.
    Band { from: (i32, i32), to: (i32, i32) },
    /// Control `index` sized by handle `handle` (0 top-left, clockwise).
    Resize { index: usize, handle: usize, from: (i32, i32), rect: [i32; 4], now: [i32; 4] },
    /// The form sized by its own handle (0 right, 1 bottom-right, 2 bottom).
    Form { handle: usize, from: (i32, i32), size: [i32; 2], now: [i32; 2] },
}

/// What a key did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyDid {
    /// It was the designer's: nothing else hears it.
    pub took: bool,
    /// Words for the clipboard (Ctrl+C, Ctrl+X).
    pub copy: Option<String>,
    /// It wants the clipboard's words (Ctrl+V): give them to [`Design::paste`].
    pub paste: bool,
}

/// One step back: what changed, kept so that putting it back gives what was there (and keeps what was
/// put back, so the same step goes forward again).
#[derive(Clone, Debug, PartialEq)]
struct Step {
    /// The form's own settings (its name, size, menus...) as they were, its controls left out; none:
    /// they did not change.
    head: Option<Box<FormFile>>,
    controls: Changed,
}

#[derive(Clone, Debug, PartialEq)]
enum Changed {
    Nothing,
    /// The same number of controls: these, by place, as they were.
    Some(Vec<(usize, Control)>),
    /// Controls added, taken away or reordered: from `at`, `was` stood where `now` controls stand now.
    Run { at: usize, was: Vec<Control>, now: usize },
}

/// What changed from `before` to `after` (`after`'s controls left as they are).
fn step_of(before: FormFile, after: &mut FormFile) -> Option<Step> {
    let mut before = before;
    let was = std::mem::take(&mut before.control);
    let now = std::mem::take(&mut after.control);
    let head = (before != *after).then(|| Box::new(before));
    let controls = if was.len() == now.len() {
        let changed: Vec<(usize, Control)> = was.into_iter().enumerate().filter(|(i, c)| *c != now[*i]).collect();
        if changed.is_empty() {
            Changed::Nothing
        } else {
            Changed::Some(changed)
        }
    } else {
        // what both start and end with stays; only the run between is kept
        let start = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
        let end = was[start..].iter().rev().zip(now[start..].iter().rev()).take_while(|(a, b)| a == b).count();
        let gone: Vec<Control> = was[start..was.len() - end].to_vec();
        Changed::Run { at: start, was: gone, now: now.len() - start - end }
    };
    after.control = now;
    if head.is_none() && controls == Changed::Nothing {
        return None;
    }
    Some(Step { head, controls })
}

/// `s` put into `f`: what `s` kept is there again, and `s` keeps what was there (the step the other way).
fn swap(f: &mut FormFile, s: &mut Step) {
    if let Some(h) = s.head.as_mut() {
        let controls = std::mem::take(&mut f.control);
        std::mem::swap(f, h);
        f.control = controls;
    }
    match &mut s.controls {
        Changed::Nothing => {}
        Changed::Some(list) => {
            for (i, c) in list.iter_mut() {
                if let Some(here) = f.control.get_mut(*i) {
                    std::mem::swap(here, c);
                }
            }
        }
        Changed::Run { at, was, now } => {
            let at = (*at).min(f.control.len());
            let end = (at + *now).min(f.control.len());
            let put = std::mem::take(was);
            let n = put.len();
            *was = f.control.splice(at..end, put).collect();
            *now = n;
        }
    }
}

/// The form being designed and what is done to it.
pub struct Design {
    pub form: FormFile,
    /// The first chosen: the one the others follow, whose properties are shown.
    pub selected: Option<usize>,
    /// The others chosen.
    pub also: Vec<usize>,
    /// The toolbox's kind to draw next; none: the pointer.
    pub tool: Option<Kind>,
    /// Changed since it was opened or saved.
    pub dirty: bool,
    /// Format > Lock controls: chosen, not moved or sized.
    pub locked: bool,
    pub grid: i32,
    pub snap_to_grid: bool,
    pub snaplines: bool,
    pub drag: Drag,
    /// The chosen controls (and what lies in the chosen containers) as they were when a move began.
    pub group: Vec<(usize, [i32; 4])>,
    /// The snaplines shown while a move snaps: (vertical, where).
    pub lines: Vec<(bool, i32)>,
    /// The page each tab control shows, by id (none: its first).
    pub pages: HashMap<String, usize>,
    undo: Vec<Step>,
    redo: Vec<Step>,
}

/// The rectangle from one corner to the other, whichever way it was drawn.
pub fn norm(a: (i32, i32), b: (i32, i32)) -> [i32; 4] {
    [a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()]
}

/// The 8 handles around `r`: corners and middles, clockwise from the top-left (canvas.rs's).
pub fn handle_points(r: [i32; 4]) -> [(i32, i32); 8] {
    let [x, y, w, h] = r;
    [(x, y), (x + w / 2, y), (x + w, y), (x + w, y + h / 2), (x + w, y + h), (x + w / 2, y + h), (x, y + h), (x, y + h / 2)]
}

/// The form's own handles, outside its right and bottom edges: right, bottom-right, bottom.
pub fn form_handle_points(size: [i32; 2]) -> [(i32, i32); 3] {
    [(size[0], size[1] / 2), (size[0], size[1]), (size[0] / 2, size[1])]
}

fn inside(p: (i32, i32), r: [i32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]
}

fn holds(outer: [i32; 4], inner: [i32; 4]) -> bool {
    inner[0] >= outer[0] && inner[1] >= outer[1] && inner[0] + inner[2] <= outer[0] + outer[2] && inner[1] + inner[3] <= outer[1] + outer[3] && (outer[2], outer[3]) != (inner[2], inner[3])
}

fn is_container(k: Kind) -> bool {
    matches!(k, Kind::Group | Kind::Tabs | Kind::Flow | Kind::Table | Kind::Panel | Kind::Split)
}

fn docked(c: &Control) -> bool {
    c.dock.as_deref().is_some_and(|d| d != "none")
}

/// About how wide a tab's words are on its tab: 8 pixels a letter (Thai's marks above and below none) and
/// its padding - as phai-ui draws a toolbar's words (os/host.rs `words_width`).
fn tab_width(words: &str) -> i32 {
    let mark = |c: &char| matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E);
    words.chars().filter(|c| !mark(c)).count() as i32 * 8 + 24
}

impl Design {
    pub fn new(form: FormFile) -> Design {
        Design { form, selected: None, also: Vec::new(), tool: None, dirty: false, locked: false, grid: 4, snap_to_grid: true, snaplines: true, drag: Drag::None, group: Vec::new(), lines: Vec::new(), pages: HashMap::new(), undo: Vec::new(), redo: Vec::new() }
    }

    /// Positions to the grid, when they snap to it.
    pub fn snap(&self, v: i32) -> i32 {
        if !self.snap_to_grid || self.grid <= 1 {
            return v;
        }
        (v as f32 / self.grid as f32).round() as i32 * self.grid
    }

    // --- steps back and forward ---

    /// One change, one step back.
    pub fn edit(&mut self, change: impl FnOnce(&mut FormFile)) {
        let before = self.form.clone();
        change(&mut self.form);
        if let Some(s) = step_of(before, &mut self.form) {
            self.undo.push(s);
            if self.undo.len() > MOST_STEPS {
                self.undo.drain(..self.undo.len() - MOST_STEPS);
            }
            self.redo.clear();
            self.dirty = true;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn steps(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// The last step taken back (Ctrl+Z); false when there is none.
    pub fn undo(&mut self) -> bool {
        self.step(true)
    }

    /// The step taken back done again (Ctrl+Y).
    pub fn redo(&mut self) -> bool {
        self.step(false)
    }

    fn step(&mut self, back: bool) -> bool {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some(mut s) = from.pop() else { return false };
        swap(&mut self.form, &mut s);
        to.push(s);
        self.keep_choice_inside();
        self.drag = Drag::None;
        self.dirty = true;
        true
    }

    fn keep_choice_inside(&mut self) {
        let n = self.form.control.len();
        if self.selected.is_some_and(|i| i >= n) {
            self.selected = None;
        }
        self.also.retain(|i| *i < n && Some(*i) != self.selected);
        if self.selected.is_none() && !self.also.is_empty() {
            self.selected = Some(self.also.remove(0));
        }
    }

    // --- what is chosen ---

    /// Everything chosen, the first one first.
    pub fn selection(&self) -> Vec<usize> {
        self.selected.into_iter().chain(self.also.iter().copied()).collect()
    }

    pub fn select(&mut self, i: Option<usize>) {
        self.also.clear();
        self.selected = i.filter(|i| *i < self.form.control.len());
    }

    pub fn select_many(&mut self, all: &[usize]) {
        let n = self.form.control.len();
        let mut seen = HashSet::new();
        let all: Vec<usize> = all.iter().copied().filter(|i| *i < n && seen.insert(*i)).collect();
        self.selected = all.first().copied();
        self.also = all.into_iter().skip(1).collect();
    }

    /// Ctrl+click: in or out of the choice.
    pub fn toggle(&mut self, i: usize) {
        if self.selected == Some(i) {
            self.selected = if self.also.is_empty() { None } else { Some(self.also.remove(0)) };
        } else if let Some(k) = self.also.iter().position(|x| *x == i) {
            self.also.remove(k);
        } else if self.selected.is_none() {
            self.selected = Some(i);
        } else {
            self.also.push(i);
        }
    }

    /// A click on one of several chosen makes it the one the others follow.
    pub fn make_primary(&mut self, i: usize) {
        if let Some(k) = self.also.iter().position(|x| *x == i) {
            self.also.remove(k);
            if let Some(old) = self.selected.replace(i) {
                self.also.insert(0, old);
            }
        }
    }

    pub fn select_all(&mut self) {
        let all: Vec<usize> = (0..self.form.control.len()).filter(|i| !self.form.control[*i].kind.is_component()).collect();
        self.select_many(&all);
    }

    // --- where each control is ---

    /// The page tab control `id` shows in the designer.
    pub fn page_of_tabs(&self, id: &str) -> usize {
        self.pages.get(id).copied().unwrap_or(0)
    }

    /// Where each control is on the form now (design pixels, the form's inside), as the program lays it
    /// out: docked ones take their edge of what is left in the form's order and `fill` the rest (as
    /// WinForms and phai-ui's drawn forms do, os/host.rs `places`); none for a component (it is in the
    /// tray) or a control on a page of a tab control that is not shown.
    pub fn rects(&self) -> Vec<Option<[i32; 4]>> {
        self.rects_at(self.form.form.size)
    }

    pub fn rects_at(&self, size: [i32; 2]) -> Vec<Option<[i32; 4]>> {
        let f = &self.form;
        let tool_h = if f.toolbar.is_empty() { 0 } else { 28 };
        let mut rest = [0, tool_h, size[0], (size[1] - tool_h).max(0)];
        let mut out: Vec<Option<[i32; 4]>> = f.control.iter().map(|c| (!c.kind.is_component()).then(|| c.rect())).collect();
        for (i, c) in f.control.iter().enumerate() {
            if c.kind.is_component() {
                continue;
            }
            let [_, _, w, h] = c.rect();
            let (w, h) = (w.max(0), h.max(0));
            let [x, y, rw, rh] = rest;
            out[i] = Some(match c.dock.as_deref().unwrap_or("none") {
                "top" => {
                    rest = [x, y + h, rw, (rh - h).max(0)];
                    [x, y, rw, h]
                }
                "bottom" => {
                    rest = [x, y, rw, (rh - h).max(0)];
                    [x, y + rh - h, rw, h]
                }
                "left" => {
                    rest = [x + w, y, (rw - w).max(0), rh];
                    [x, y, w, rh]
                }
                "right" => {
                    rest = [x, y, (rw - w).max(0), rh];
                    [x + rw - w, y, w, rh]
                }
                _ => continue,
            });
        }
        for (i, c) in f.control.iter().enumerate() {
            if c.dock.as_deref() == Some("fill") {
                out[i] = Some(rest);
            }
        }
        // a status bar along the bottom, the form's width (as Windows docks it)
        for (i, c) in f.control.iter().enumerate() {
            if c.kind == Kind::Statusbar && !docked(c) {
                let h = c.rect()[3].max(1);
                out[i] = Some([0, size[1] - h, size[0], h]);
            }
        }
        // controls on a tab control's page that is not shown are not there; the first tab control
        // when the control names none (`page_of`)
        let tabs: Vec<&Control> = f.control.iter().filter(|c| c.kind == Kind::Tabs).collect();
        if !tabs.is_empty() {
            let shown: HashMap<&str, usize> = tabs.iter().map(|t| (t.id.as_str(), self.page_of_tabs(&t.id))).collect();
            for (i, c) in f.control.iter().enumerate() {
                let Some(page) = c.page else { continue };
                let of = c.page_of.as_deref().unwrap_or(tabs[0].id.as_str());
                if shown.get(of).is_some_and(|p| *p != page) {
                    out[i] = None;
                }
            }
        }
        out
    }

    /// The control under `p`: the smallest that holds it (what is in a container before the container),
    /// the first in the form's order among those as small; a group by its frame and title only, so
    /// what is inside it can be drawn round.
    pub fn hit(&self, rects: &[Option<[i32; 4]>], p: (i32, i32)) -> Option<usize> {
        let mut best: Option<(usize, i64)> = None;
        for (i, r) in rects.iter().enumerate() {
            let Some(r) = *r else { continue };
            if !inside(p, r) {
                continue;
            }
            if self.form.control.get(i).is_some_and(|c| c.kind == Kind::Group) {
                let [x, y, w, h] = r;
                let within = p.0 > x + 6 && p.0 < x + w - 6 && p.1 > y + 16 && p.1 < y + h - 6;
                if within {
                    continue;
                }
            }
            let area = r[2] as i64 * r[3] as i64;
            if best.is_none_or(|(_, a)| area < a) {
                best = Some((i, area));
            }
        }
        best.map(|(i, _)| i)
    }

    /// The handle of the chosen control under `p` (`tol` design pixels around it: a handle is the same
    /// size on the screen whatever the zoom).
    pub fn hit_handle(&self, rects: &[Option<[i32; 4]>], p: (i32, i32), tol: i32) -> Option<usize> {
        let i = self.selected?;
        let c = self.form.control.get(i)?;
        if docked(c) || c.kind.is_component() {
            return None;
        }
        let r = (*rects.get(i)?)?;
        handle_points(r).iter().position(|(x, y)| (p.0 - x).abs() <= tol && (p.1 - y).abs() <= tol)
    }

    /// The form's own handle under `p` (nothing chosen).
    pub fn hit_form_handle(&self, p: (i32, i32), tol: i32) -> Option<usize> {
        if self.selected.is_some() {
            return None;
        }
        form_handle_points(self.form.form.size).iter().position(|(x, y)| (p.0 - x).abs() <= tol && (p.1 - y).abs() <= tol)
    }

    fn may_move(&self, i: usize) -> bool {
        self.form.control.get(i).is_some_and(|c| !docked(c) && c.locked != Some(true) && !c.kind.is_component())
    }

    // --- the mouse ---

    /// The button pressed at `p` (the form's design pixels; outside the form too). `tol`: a handle's
    /// reach in design pixels. Ctrl: a control in or out of the choice.
    pub fn press(&mut self, p: (i32, i32), ctrl: bool, tol: i32) {
        let rects = self.rects();
        self.lines.clear();
        if let Some(kind) = self.tool {
            let size = self.form.form.size;
            let at = (self.snap(p.0).clamp(0, size[0]), self.snap(p.1).clamp(0, size[1]));
            self.drag = Drag::Create { kind, from: at, to: at };
            return;
        }
        if let Some(handle) = self.hit_form_handle(p, tol) {
            let size = self.form.form.size;
            self.drag = Drag::Form { handle, from: p, size, now: size };
            return;
        }
        let locked = self.locked || self.selected.is_some_and(|i| self.form.control.get(i).is_some_and(|c| c.locked == Some(true)));
        if let (Some(i), Some(handle), false) = (self.selected, self.hit_handle(&rects, p, tol), locked) {
            if let Some(r) = rects[i] {
                self.drag = Drag::Resize { index: i, handle, from: p, rect: r, now: r };
                return;
            }
        }
        let size = self.form.form.size;
        let on_form = p.0 >= 0 && p.1 >= 0 && p.0 < size[0] && p.1 < size[1];
        match self.hit(&rects, p).filter(|_| on_form) {
            Some(i) => {
                // a tab control's row of tabs: the page clicked shown, as Visual Studio's designer does
                self.show_page_at(i, rects[i], p);
                if ctrl {
                    self.toggle(i);
                    return;
                }
                if !self.selection().contains(&i) {
                    self.select(Some(i));
                } else if self.selected != Some(i) {
                    self.make_primary(i);
                }
                if self.locked {
                    return;
                }
                self.group = self.moving_group(&rects);
                if !self.group.is_empty() {
                    self.drag = Drag::Move { from: p, d: (0, 0) };
                }
            }
            None if on_form => {
                if !ctrl {
                    self.select(None);
                }
                self.drag = Drag::Band { from: p, to: p };
            }
            None => self.select(None),
        }
    }

    /// A press on tab control `i`'s row of tabs at `p` shows that page.
    fn show_page_at(&mut self, i: usize, r: Option<[i32; 4]>, p: (i32, i32)) {
        let Some(c) = self.form.control.get(i).filter(|c| c.kind == Kind::Tabs) else { return };
        let Some(r) = r else { return };
        if p.1 >= r[1] + TAB_STRIP {
            return;
        }
        let mut x = r[0];
        for (k, t) in c.tabs.iter().enumerate() {
            let w = tab_width(t);
            if p.0 >= x && p.0 < x + w {
                let id = c.id.clone();
                self.pages.insert(id, k);
                return;
            }
            x += w;
        }
    }

    /// The chosen that may move, the first chosen first, and what lies in the chosen containers with them.
    /// Containers chosen × controls on the form: each container looks at each control once.
    fn moving_group(&self, rects: &[Option<[i32; 4]>]) -> Vec<(usize, [i32; 4])> {
        let chosen: Vec<usize> = self.selection().into_iter().filter(|i| self.may_move(*i)).collect();
        let mut taken: HashSet<usize> = chosen.iter().copied().collect();
        let mut group: Vec<(usize, [i32; 4])> = chosen.iter().filter_map(|i| Some((*i, rects.get(*i).copied().flatten()?))).collect();
        let boxes: Vec<[i32; 4]> = chosen.iter().filter(|i| self.form.control.get(**i).is_some_and(|c| is_container(c.kind))).filter_map(|i| rects.get(*i).copied().flatten()).collect();
        if !boxes.is_empty() {
            for (j, c) in self.form.control.iter().enumerate() {
                if taken.contains(&j) || docked(c) || c.kind.is_component() || c.kind == Kind::Statusbar {
                    continue;
                }
                // a control on a page not shown goes with its tab control too: its place as designed
                let r = c.rect();
                if boxes.iter().any(|b| holds(*b, r)) {
                    taken.insert(j);
                    group.push((j, r));
                }
            }
        }
        group
    }

    /// The pointer moved to `p` with the button held.
    pub fn drag_to(&mut self, p: (i32, i32)) {
        let size = self.form.form.size;
        match self.drag {
            Drag::Create { kind, from, .. } => {
                let to = (self.snap(p.0).clamp(0, size[0]), self.snap(p.1).clamp(0, size[1]));
                self.drag = Drag::Create { kind, from, to };
            }
            Drag::Move { from, .. } => {
                let Some(&(_, first)) = self.group.first() else { return };
                let raw = (p.0 - from.0, p.1 - from.1);
                let moved = [first[0] + raw.0, first[1] + raw.1, first[2], first[3]];
                let (shift, lines) = if self.snaplines {
                    let moving: HashSet<usize> = self.group.iter().map(|(i, _)| *i).collect();
                    let rects = self.rects();
                    let others: Vec<[i32; 4]> = rects.iter().enumerate().filter(|(i, _)| !moving.contains(i)).filter_map(|(_, r)| *r).collect();
                    phai_form::arrange::snaplines(moved, &others, size, MARGIN)
                } else {
                    ((0, 0), Vec::new())
                };
                let snapped_x = lines.iter().any(|(v, _)| *v);
                let snapped_y = lines.iter().any(|(v, _)| !*v);
                let mut d = (if snapped_x { raw.0 + shift.0 } else { self.snap(first[0] + raw.0) - first[0] }, if snapped_y { raw.1 + shift.1 } else { self.snap(first[1] + raw.1) - first[1] });
                // dragged off the form: the first keeps KEEP pixels on it
                let (fw, fh) = (first[2].max(1), first[3].max(1));
                let x = (first[0] + d.0).clamp(KEEP.min(fw) - fw, size[0] - KEEP.min(fw));
                let y = (first[1] + d.1).clamp(KEEP.min(fh) - fh, size[1] - KEEP.min(fh));
                d = (x - first[0], y - first[1]);
                self.lines = lines;
                self.drag = Drag::Move { from, d };
            }
            Drag::Band { from, .. } => self.drag = Drag::Band { from, to: p },
            Drag::Resize { index, handle, from, rect, .. } => {
                let (dx, dy) = (p.0 - from.0, p.1 - from.1);
                let [mut x, mut y, mut w, mut h] = rect;
                if matches!(handle, 0 | 6 | 7) {
                    let nx = self.snap(x + dx).min(x + w - 1);
                    w += x - nx;
                    x = nx;
                }
                if matches!(handle, 2..=4) {
                    w = self.snap(x + w + dx) - x;
                }
                if matches!(handle, 0..=2) {
                    let ny = self.snap(y + dy).min(y + h - 1);
                    h += y - ny;
                    y = ny;
                }
                if matches!(handle, 4..=6) {
                    h = self.snap(y + h + dy) - y;
                }
                let g = self.grid.max(1);
                self.drag = Drag::Resize { index, handle, from, rect, now: [x, y, w.max(g), h.max(g)] };
            }
            Drag::Form { handle, from, size: was, .. } => {
                let w = if handle <= 1 { self.snap(was[0] + p.0 - from.0) } else { was[0] };
                let h = if handle >= 1 { self.snap(was[1] + p.1 - from.1) } else { was[1] };
                self.drag = Drag::Form { handle, from, size: was, now: [w.clamp(120, 8000), h.clamp(80, 8000)] };
            }
            Drag::None => {}
        }
    }

    /// Where control `i` is shown now: moved or sized with the drag.
    pub fn shown_rect(&self, rects: &[Option<[i32; 4]>], i: usize) -> Option<[i32; 4]> {
        match self.drag {
            Drag::Move { d, .. } => {
                if let Some((_, r)) = self.group.iter().find(|(g, _)| *g == i) {
                    return Some([r[0] + d.0, r[1] + d.1, r[2], r[3]]);
                }
            }
            Drag::Resize { index, now, .. } if index == i => return Some(now),
            _ => {}
        }
        rects.get(i).copied().flatten()
    }

    /// The form's size shown now (while its edge is dragged, the dragged size).
    pub fn shown_size(&self) -> [i32; 2] {
        match self.drag {
            Drag::Form { now, .. } => now,
            _ => self.form.form.size,
        }
    }

    /// The button let go: what the drag did is one step back.
    pub fn release(&mut self) {
        let drag = std::mem::replace(&mut self.drag, Drag::None);
        self.lines.clear();
        match drag {
            Drag::Create { kind, from, to } => {
                let mut r = norm(from, to);
                if r[2] < 8 && r[3] < 8 {
                    let (w, h) = kind.default_size();
                    r[2] = w;
                    r[3] = h;
                }
                self.add(kind, r);
                self.tool = None;
            }
            Drag::Move { d, .. } => {
                let group = std::mem::take(&mut self.group);
                if d != (0, 0) {
                    self.edit(|f| {
                        for (i, r) in &group {
                            if let Some(c) = f.control.get_mut(*i) {
                                c.bounds = Some([r[0] + d.0, r[1] + d.1, r[2], r[3]]);
                            }
                        }
                    });
                }
            }
            Drag::Band { from, to } => {
                let [bx, by, bw, bh] = norm(from, to);
                if bw > 2 || bh > 2 {
                    let touched: Vec<usize> = self.rects().iter().enumerate().filter_map(|(i, r)| r.map(|r| (i, r))).filter(|(_, [x, y, w, h])| *x < bx + bw && bx < x + w && *y < by + bh && by < y + h).map(|(i, _)| i).collect();
                    self.select_many(&touched);
                }
            }
            Drag::Resize { index, rect, now, .. } => {
                if now != rect {
                    self.edit(|f| {
                        if let Some(c) = f.control.get_mut(index) {
                            c.bounds = Some(now);
                        }
                    });
                }
            }
            Drag::Form { size, now, .. } => {
                if now != size {
                    self.edit(|f| f.form.size = now);
                }
            }
            Drag::None => {}
        }
    }

    /// The drag let go without its change (Escape, or the pointer lost).
    pub fn cancel(&mut self) {
        self.drag = Drag::None;
        self.group.clear();
        self.lines.clear();
    }

    /// A new id for a control of `kind`: `button1`, `button2`... the first not taken, found with one set.
    pub fn next_id(&self, kind: Kind) -> String {
        let taken: HashSet<&str> = self.form.control.iter().map(|c| c.id.as_str()).collect();
        (1..).map(|n| format!("{}{n}", kind.name())).find(|id| !taken.contains(id.as_str())).unwrap_or_default()
    }

    /// A control of `kind` at `r`, chosen: one step back. On a tab control's page shown, it is that page's.
    pub fn add(&mut self, kind: Kind, r: [i32; 4]) -> usize {
        let id = self.next_id(kind);
        let mut c = Control::new(kind, &id, r);
        if kind == Kind::Statusbar {
            c.bounds = Some([0, 0, 0, 26]);
        }
        // the smallest tab control that holds it: on the page it shows
        let rects = self.rects();
        let tabs = self.form.control.iter().enumerate().filter(|(_, t)| t.kind == Kind::Tabs).filter_map(|(i, t)| Some((t, rects[i]?))).filter(|(_, tr)| holds(*tr, r)).min_by_key(|(_, tr)| tr[2] as i64 * tr[3] as i64);
        if let Some((t, _)) = tabs {
            c.page = Some(self.page_of_tabs(&t.id));
            if self.form.control.iter().filter(|x| x.kind == Kind::Tabs).count() > 1 {
                c.page_of = Some(t.id.clone());
            }
        }
        self.edit(|f| f.control.push(c));
        let at = self.form.control.len() - 1;
        self.select(Some(at));
        at
    }

    /// The chosen taken away: one step back.
    pub fn delete_selected(&mut self) {
        let mut chosen = self.selection();
        if chosen.is_empty() {
            return;
        }
        chosen.sort_unstable();
        chosen.dedup();
        let gone: HashSet<usize> = chosen.iter().copied().collect();
        self.edit(|f| {
            let all = std::mem::take(&mut f.control);
            f.control = all.into_iter().enumerate().filter(|(i, _)| !gone.contains(i)).map(|(_, c)| c).collect();
        });
        self.select(None);
    }

    // --- the clipboard ---

    /// The chosen as the clipboard's words (the same as Windows' designer copies).
    pub fn copy(&self) -> Option<String> {
        let chosen: Vec<Control> = self.selection().into_iter().filter_map(|i| self.form.control.get(i).cloned()).collect();
        (!chosen.is_empty()).then(|| phai_form::arrange::to_clipboard(&chosen))
    }

    /// Controls from the clipboard's words added and chosen; false when the words are not controls.
    pub fn paste(&mut self, text: &str) -> bool {
        let Some(new) = phai_form::arrange::from_clipboard(text, &self.form, self.grid * 2) else { return false };
        let first = self.form.control.len();
        let n = new.len();
        self.edit(|f| f.control.extend(new));
        self.select_many(&(first..first + n).collect::<Vec<_>>());
        true
    }

    // --- the keyboard ---

    /// A key (Windows' virtual-key codes, as phai-ui gives them on every system): the arrows move the
    /// chosen a pixel (Shift: size them; Ctrl: on to the next line another control's edge or the margin
    /// makes), Delete takes them away, Escape lets go of a drag or the choice, Tab chooses the next,
    /// Ctrl+A all, Ctrl+C / X / V the clipboard, Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) back and forward.
    pub fn key(&mut self, vk: u16, ctrl: bool, shift: bool) -> KeyDid {
        let took = KeyDid { took: true, ..KeyDid::default() };
        match (vk, ctrl) {
            (0x1B, _) => {
                if self.drag != Drag::None {
                    self.cancel();
                } else if self.tool.is_some() {
                    self.tool = None;
                } else {
                    self.select(None);
                }
                return took;
            }
            (0x5A, true) => {
                if shift { self.redo() } else { self.undo() };
                return took;
            }
            (0x59, true) => {
                self.redo();
                return took;
            }
            (0x41, true) => {
                self.select_all();
                return took;
            }
            (0x43, true) => return KeyDid { took: true, copy: self.copy(), paste: false },
            (0x58, true) => {
                let copy = self.copy();
                self.delete_selected();
                return KeyDid { took: true, copy, paste: false };
            }
            (0x56, true) => return KeyDid { took: true, copy: None, paste: true },
            (0x09, false) => {
                // Tab: the next control (Shift: the one before), in the form's order
                let shown: Vec<usize> = self.rects().iter().enumerate().filter_map(|(i, r)| r.map(|_| i)).collect();
                if !shown.is_empty() {
                    let k = self.selected.and_then(|s| shown.iter().position(|i| *i == s));
                    let next = match (k, shift) {
                        (None, false) => 0,
                        (None, true) => shown.len() - 1,
                        (Some(k), false) => (k + 1) % shown.len(),
                        (Some(k), true) => (k + shown.len() - 1) % shown.len(),
                    };
                    self.select(Some(shown[next]));
                }
                return took;
            }
            _ => {}
        }
        if self.selected.is_none() {
            return KeyDid::default();
        }
        let chosen = self.selection();
        if vk == 0x2E {
            self.delete_selected();
            return took;
        }
        let (dx, dy) = match vk {
            0x25 => (-1, 0),
            0x27 => (1, 0),
            0x26 => (0, -1),
            0x28 => (0, 1),
            _ => return KeyDid::default(),
        };
        // locked - all, or one of those chosen: the arrows move nothing, and are still the designer's
        if self.locked || chosen.iter().any(|i| self.form.control.get(*i).is_some_and(|c| c.locked == Some(true) || docked(c))) {
            return took;
        }
        let (dx, dy) = if ctrl {
            let rects = self.rects();
            let first = self.selected.and_then(|i| rects[i]).unwrap_or_default();
            let moving: HashSet<usize> = chosen.iter().copied().collect();
            let others: Vec<[i32; 4]> = rects.iter().enumerate().filter(|(i, _)| !moving.contains(i)).filter_map(|(_, r)| *r).collect();
            let size = self.form.form.size;
            if dx != 0 {
                (phai_form::arrange::next_stop(first, &others, size, MARGIN, true, dx, shift), 0)
            } else {
                (0, phai_form::arrange::next_stop(first, &others, size, MARGIN, false, dy, shift))
            }
        } else {
            (dx, dy)
        };
        self.edit(|f| {
            for i in &chosen {
                if let Some(c) = f.control.get_mut(*i) {
                    let [x, y, w, h] = c.rect();
                    c.bounds = Some(if shift { [x, y, (w + dx).max(1), (h + dy).max(1)] } else { [x + dx, y + dy, w, h] });
                }
            }
        });
        took
    }

    /// Format > Align, Make Same Size, Spacing, Center (the Layout bar): the chosen controls not docked arranged
    /// by `op` (the first chosen is the one the others follow), one step back. Lifted from ide.rs `format`.
    pub fn format(&mut self, op: phai_form::arrange::Op) -> bool {
        let chosen: Vec<usize> = self.selection().into_iter().filter(|i| self.form.control.get(*i).is_some_and(|c| !docked(c))).collect();
        if chosen.is_empty() || chosen.len() < 2 && !op.works_alone() {
            return false;
        }
        let mut rects: Vec<[i32; 4]> = chosen.iter().map(|i| self.form.control[*i].rect()).collect();
        let size = self.form.form.size;
        phai_form::arrange::arrange_in(&mut rects, 0, op, size, self.grid * 2);
        self.edit(|f| {
            for (i, r) in chosen.iter().zip(&rects) {
                f.control[*i].bounds = Some(*r);
            }
        });
        true
    }

    /// Format > Order: the chosen controls brought to the front (first in the form, drawn over the rest as
    /// Windows' z-order has them) or sent to the back, still chosen; one step back. Lifted from ide.rs `restack`.
    pub fn restack(&mut self, front: bool) -> bool {
        let mut chosen = self.selection();
        if chosen.is_empty() {
            return false;
        }
        chosen.sort_unstable();
        let mut moved: Vec<usize> = Vec::new();
        self.edit(|f| {
            let taken: Vec<Control> = chosen.iter().rev().map(|i| f.control.remove(*i)).collect::<Vec<_>>().into_iter().rev().collect();
            let n = taken.len();
            if front {
                for (k, c) in taken.into_iter().enumerate() {
                    f.control.insert(k, c);
                }
                moved = (0..n).collect();
            } else {
                let start = f.control.len();
                f.control.extend(taken);
                moved = (start..start + n).collect();
            }
        });
        self.select_many(&moved);
        true
    }

    /// What the status bar says of the drag (canvas.rs's `say_drag`).
    pub fn drag_words(&self) -> Option<String> {
        Some(match self.drag {
            Drag::Create { from, to, .. } => {
                let r = norm(from, to);
                format!("{}, {}  ·  {} × {}", r[0], r[1], r[2], r[3])
            }
            Drag::Resize { now, .. } => format!("{}, {}  ·  {} × {}", now[0], now[1], now[2], now[3]),
            Drag::Move { d, .. } => {
                let r = self.group.first()?.1;
                format!("{}, {}", r[0] + d.0, r[1] + d.1)
            }
            Drag::Band { from, to } => {
                let r = norm(from, to);
                format!("{} × {}", r[2], r[3])
            }
            Drag::Form { now, .. } => format!("{} × {}", now[0], now[1]),
            Drag::None => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form_with(n: usize) -> FormFile {
        let mut f = FormFile::new("MainWindow");
        f.form.size = [800, 600];
        for k in 0..n {
            let (x, y) = ((k % 20) as i32 * 36, (k / 20) as i32 * 24);
            f.control.push(Control::new(Kind::Button, &format!("button{}", k + 1), [x, y, 30, 20]));
        }
        f
    }

    #[test]
    fn format_and_order_take_one_step_back() {
        let mut f = form_with(3);
        f.control[2].bounds = Some([72, 50, 30, 20]);
        let mut d = Design::new(f.clone());
        d.select_many(&[0, 2]);
        assert!(d.format(phai_form::arrange::Op::Tops));
        assert_eq!(d.form.control[2].rect()[1], d.form.control[0].rect()[1]);
        assert!(d.restack(false), "sent to the back");
        assert_eq!(d.form.control.last().map(|c| c.id.as_str()), Some("button3"));
        assert_eq!(d.selection().len(), 2);
        d.undo();
        d.undo();
        assert_eq!(d.form, f);
        // one control alone cannot be aligned to another
        d.select_many(&[1]);
        assert!(!d.format(phai_form::arrange::Op::Lefts));
    }

    #[test]
    fn a_button_is_drawn_from_the_toolbox_moved_and_sized() {
        let mut d = Design::new(FormFile::new("MainWindow"));
        d.tool = Some(Kind::Button);
        d.press((40, 41), false, 4);
        d.release();
        assert_eq!(d.form.control.len(), 1);
        let c = &d.form.control[0];
        assert_eq!((c.id.as_str(), c.rect()), ("button1", [40, 40, 75, 23]));
        assert_eq!(d.selected, Some(0));
        assert_eq!(d.tool, None);
        // moved: pressed on it, dragged, let go
        d.press((50, 50), false, 4);
        d.drag_to((90, 70));
        assert!(matches!(d.drag, Drag::Move { .. }));
        d.release();
        assert_eq!(d.form.control[0].rect()[..2], [80, 60]);
        // sized by its bottom-right handle
        let r = d.form.control[0].rect();
        d.press((r[0] + r[2], r[1] + r[3]), false, 4);
        assert!(matches!(d.drag, Drag::Resize { handle: 4, .. }));
        d.drag_to((r[0] + r[2] + 25, r[1] + r[3] + 9));
        d.release();
        assert_eq!(d.form.control[0].rect(), [80, 60, 100, 32]);
        // three steps back give the empty form
        assert!(d.undo() && d.undo() && d.undo());
        assert!(d.form.control.is_empty());
        assert!(!d.undo());
        assert!(d.redo() && d.redo() && d.redo());
        assert_eq!(d.form.control[0].rect(), [80, 60, 100, 32]);
    }

    #[test]
    fn what_is_inside_a_container_is_chosen_and_moves_with_it() {
        let mut f = FormFile::new("MainWindow");
        f.form.size = [600, 400];
        f.control.push(Control::new(Kind::Split, "split1", [0, 0, 600, 400]));
        let mut tabs = Control::new(Kind::Tabs, "tabs1", [10, 10, 300, 300]);
        tabs.tabs = vec!["หน้าแรก".into(), "Second".into()];
        f.control.push(tabs);
        f.control.push(Control::new(Kind::Panel, "panel1", [20, 40, 200, 200]));
        let mut b = Control::new(Kind::Button, "button1", [30, 50, 75, 23]);
        b.page = Some(0);
        f.control.push(b);
        let mut d = Design::new(f);
        let rects = d.rects();
        assert_eq!(d.hit(&rects, (35, 55)), Some(3), "the button, not the panel, tabs or split it lies in");
        assert_eq!(d.hit(&rects, (150, 150)), Some(2));
        assert_eq!(d.hit(&rects, (500, 380)), Some(0));
        // the panel moved: the button in it goes with it
        d.press((150, 150), false, 4);
        d.drag_to((170, 162));
        d.release();
        assert_eq!(d.form.control[2].rect()[..2], [40, 52]);
        assert_eq!(d.form.control[3].rect()[..2], [50, 62]);
        // the second page shown: the button on the first is not there
        d.pages.insert("tabs1".into(), 1);
        assert_eq!(d.rects()[3], None);
        // a press on the first tab shows it again
        d.press((15, 15), false, 4);
        d.release();
        assert_eq!(d.page_of_tabs("tabs1"), 0);
        assert!(d.rects()[3].is_some());
    }

    #[test]
    fn a_control_dragged_off_the_form_keeps_a_little_on_it() {
        let mut d = Design::new(form_with(1));
        d.press((5, 5), false, 4);
        d.drag_to((-2000, 5000));
        d.release();
        let [x, y, w, h] = d.form.control[0].rect();
        assert_eq!((x + w, y), (KEEP, 600 - KEEP));
        assert_eq!(h, 20);
    }

    #[test]
    fn the_band_chooses_what_it_touches_and_keys_move_size_and_delete() {
        let mut d = Design::new(form_with(40));
        d.press((0, 0), false, 1);
        assert!(matches!(d.drag, Drag::Band { .. }) || d.selected.is_some());
        let mut d = Design::new(form_with(40));
        d.press((790, 590), false, 1);
        d.drag_to((60, 30));
        d.release();
        // the band from (60, 30) touches buttons from the second column on, in rows 2 and below
        assert!(d.selection().len() > 10, "{:?}", d.selection());
        let before = d.form.control.clone();
        let chosen = d.selection();
        assert!(d.key(0x27, false, false).took);
        for i in &chosen {
            assert_eq!(d.form.control[*i].rect()[0], before[*i].rect()[0] + 1);
        }
        d.key(0x28, false, true);
        assert_eq!(d.form.control[chosen[0]].rect()[3], before[chosen[0]].rect()[3] + 1);
        let n = d.form.control.len();
        d.key(0x2E, false, false);
        assert_eq!(d.form.control.len(), n - chosen.len());
        d.key(0x5A, true, false);
        d.key(0x5A, true, false);
        d.key(0x5A, true, false);
        assert_eq!(d.form.control, before);
        d.key(0x59, true, false);
        d.key(0x5A, true, true);
        d.key(0x5A, true, true);
        assert_eq!(d.form.control.len(), n - chosen.len());
    }

    #[test]
    fn copy_and_paste_make_new_ids_and_thai_words_stay() {
        let mut d = Design::new(FormFile::new("MainWindow"));
        d.tool = Some(Kind::Label);
        d.press((20, 20), false, 4);
        d.release();
        d.edit(|f| f.control[0].text = Some("ชื่อลูกค้า".into()));
        let did = d.key(0x43, true, false);
        let words = did.copy.expect("copied");
        assert!(d.paste(&words));
        assert_eq!(d.form.control.len(), 2);
        assert_eq!(d.form.control[1].text.as_deref(), Some("ชื่อลูกค้า"));
        assert_ne!(d.form.control[1].id, d.form.control[0].id);
        assert_eq!(d.selected, Some(1));
        assert!(!d.paste("not controls"));
    }

    #[test]
    fn the_form_is_sized_by_its_own_handle() {
        let mut d = Design::new(FormFile::new("MainWindow"));
        let [w, h] = d.form.form.size;
        d.press((w, h), false, 4);
        assert!(matches!(d.drag, Drag::Form { handle: 1, .. }));
        d.drag_to((w + 101, h + 50));
        assert_eq!(d.shown_size(), [w + 100, h + 52]);
        d.release();
        assert_eq!(d.form.form.size, [w + 100, h + 52]);
        d.undo();
        assert_eq!(d.form.form.size, [w, h]);
    }

    /// The quickest of five runs of `f` (other builds on the machine slow some of them: two runs once
    /// gave 16 ms against 229 ms, alone 4x).
    fn quickest(mut f: impl FnMut() -> std::time::Duration) -> std::time::Duration {
        (0..5).map(|_| f()).min().unwrap_or_default()
    }

    /// Time that grows with the count, not as its square: four times the controls take well under the
    /// sixteen times a square would (checked so, not against seconds: an absolute limit failed while
    /// other sessions built on the machine, 2026-12-18: 10.6 s against 10 s, 4 s alone).
    fn grows_linearly(quarter: std::time::Duration, all: std::time::Duration) {
        assert!(all < quarter * 10 + std::time::Duration::from_millis(50), "a quarter {quarter:?}, all {all:?}");
    }

    /// A thousand steps on `n` controls: what is kept, and that undo and redo come back; its time.
    fn thousand_steps(n: usize) -> std::time::Duration {
        let mut d = Design::new(form_with(n));
        let start = d.form.clone();
        let t = std::time::Instant::now();
        for k in 0..1000 {
            d.select(Some(k % n));
            d.key(if k % 2 == 0 { 0x27 } else { 0x28 }, false, false);
        }
        // a control added and one taken away, among them
        d.add(Kind::Label, [700, 500, 60, 23]);
        d.select(Some(3));
        d.delete_selected();
        assert_eq!(d.steps().0, 1002);
        // each step keeps one control (or a run of one), never the form
        let kept: usize = d
            .undo
            .iter()
            .map(|s| match &s.controls {
                Changed::Some(v) => v.len(),
                Changed::Run { was, .. } => was.len(),
                Changed::Nothing => 0,
            } + s.head.as_ref().map_or(0, |h| h.control.len()))
            .sum();
        assert!(kept <= 1002, "{kept} controls kept for 1,002 steps");
        while d.undo() {}
        assert_eq!(d.form, start);
        while d.redo() {}
        assert_eq!(d.form.control.len(), n);
        t.elapsed()
    }

    #[test]
    fn a_thousand_steps_on_five_hundred_controls_keep_only_what_changed() {
        // each step clones the whole form (`edit`): the cost to take away when this grows
        grows_linearly(quickest(|| thousand_steps(125)), quickest(|| thousand_steps(500)));
    }

    /// `n` controls selected and dragged 200 times, then 500 points hit: its time.
    fn hit_and_moved(n: usize) -> std::time::Duration {
        let mut d = Design::new(form_with(n));
        let t = std::time::Instant::now();
        d.select_all();
        d.press((5, 5), false, 4);
        for k in 0..200 {
            d.drag_to((5 + k % 40, 5 + k % 30));
        }
        d.release();
        let rects = d.rects();
        for k in 0..500 {
            let _ = d.hit(&rects, ((k % 20) * 36 + 3, (k / 20) * 24 + 3));
        }
        let took = t.elapsed();
        assert_eq!(d.next_id(Kind::Button), format!("button{}", n + 1));
        took
    }

    #[test]
    fn five_hundred_controls_are_hit_and_moved_quickly() {
        grows_linearly(quickest(|| hit_and_moved(125)), quickest(|| hit_and_moved(500)));
    }

    #[test]
    fn docked_controls_take_their_edges() {
        let mut f = FormFile::new("MainWindow");
        f.form.size = [400, 300];
        let mut top = Control::new(Kind::Panel, "top", [0, 0, 50, 40]);
        top.dock = Some("top".into());
        let mut fill = Control::new(Kind::Textarea, "body", [0, 0, 10, 10]);
        fill.dock = Some("fill".into());
        f.control.push(top);
        f.control.push(fill);
        f.control.push(Control::new(Kind::Timer, "timer1", [0, 0, 0, 0]));
        let d = Design::new(f);
        let r = d.rects();
        assert_eq!(r[0], Some([0, 0, 400, 40]));
        assert_eq!(r[1], Some([0, 40, 400, 260]));
        assert_eq!(r[2], None);
        // docked: no handles, and the arrows do not move it
        let mut d = d;
        d.select(Some(0));
        assert_eq!(d.hit_handle(&r, (400, 40), 4), None);
        assert!(d.key(0x27, false, false).took);
        assert_eq!(d.form.control[0].rect(), [0, 0, 50, 40]);
    }

    #[test]
    fn an_older_form_opens_and_is_designed() {
        // a form written before toolbars and events were kept: what it has stays, what it lacks is the default
        let src = "format = 1\n\n[form]\nname = \"Old\"\ntitle = \"เก่า\"\nsize = [300, 200]\n\n[[control]]\nkind = \"button\"\nid = \"ok\"\ntext = \"ตกลง\"\nbounds = [10, 10, 75, 23]\n";
        let f = FormFile::parse(src).expect("an old form reads");
        let mut d = Design::new(f);
        d.press((20, 20), false, 4);
        d.drag_to((30, 30));
        d.release();
        assert_eq!(d.form.control[0].rect()[..2], [20, 20]);
        assert_eq!(d.form.control[0].text.as_deref(), Some("ตกลง"));
    }
}
