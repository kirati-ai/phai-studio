//! The design surface drawn (docs/studio-on-linux.md, step 4): the form being designed drawn by the same
//! drawn backend that runs the program (phai-surface draws a Windows form on Linux from the same kinds and
//! classes phai-ui's drawn forms give it, os/host.rs), and over it Studio's own layer, through phai-surface's
//! painter: the canvas round the form, its title bar, the grid, rulers, the component tray, the chosen
//! control's handles and the others' corner marks, the band, the control being drawn, the snaplines and the
//! form's own handles. Zoom is the painter's (`phai_surface::Scaled`): the form and the canvas grow, the
//! handles, rulers' words and lines stay the screen's size. What the pointer means is asked of [`View`]:
//! a point on the surface turned into the form's design pixels for [`crate::design::Design`].
//!
//! What it bears: only what is in view is drawn (the grid's dots and the rulers' marks are those of the
//! part shown, spaced so they never fall closer than a few pixels at any zoom); 500 controls are drawn in
//! one pass; a control off the form is cut at the form's edge, as the program would cut it.

use phai_form::{FormFile, HasProps, Kind};
use phai_surface::{rgba, Control, Form, Live, Painter, Rect, Rgb, Scaled};

use crate::design::{form_handle_points, handle_points, norm, Design, Drag, HANDLE};

/// The canvas's margin round the form, design pixels (canvas.rs's MARGIN).
pub const MARGIN: i32 = 16;
/// The form's title bar on the canvas, design pixels (canvas.rs's TITLE: Windows 11's).
pub const TITLE: i32 = 31;
/// The rulers along the top and the left, the screen's pixels.
pub const RULER: i32 = 18;
/// The component tray's chips under the form: their height and the gap above them, design pixels.
pub const CHIP_H: i32 = 26;
const CHIP_GAP: i32 = 12;

/// The zooms the designer steps through, per cent.
pub const ZOOMS: [i32; 10] = [50, 67, 75, 100, 125, 150, 200, 250, 300, 400];

const CANVAS: u32 = 0xffe9_eaee;
const ACCENT: Rgb = (0x12, 0x85, 0x5f);
const WHITE: u32 = 0xffff_ffff;

fn accent(a: u8) -> u32 {
    rgba(ACCENT.0, ACCENT.1, ACCENT.2, a)
}

/// How the surface shows the form: its zoom and how far it is scrolled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Per cent, 50 to 400.
    pub zoom: i32,
    /// How far the canvas is scrolled, design pixels.
    pub scroll: (i32, i32),
}

impl Default for View {
    fn default() -> View {
        View { zoom: 100, scroll: (0, 0) }
    }
}

impl View {
    pub fn scale(&self) -> f32 {
        self.zoom.clamp(ZOOMS[0], ZOOMS[ZOOMS.len() - 1]) as f32 / 100.0
    }

    /// The next zoom in (`step` 1) or out (-1), kept among [`ZOOMS`]; 0: 100 %.
    pub fn zoomed(&self, step: i32) -> View {
        let zoom = match step {
            0 => 100,
            s if s > 0 => ZOOMS.iter().copied().find(|z| *z > self.zoom).unwrap_or(ZOOMS[ZOOMS.len() - 1]),
            _ => ZOOMS.iter().rev().copied().find(|z| *z < self.zoom).unwrap_or(ZOOMS[0]),
        };
        View { zoom, ..*self }
    }

    /// Where the form's inside starts on the canvas, design pixels (the rulers before it).
    pub fn origin(&self) -> (i32, i32) {
        let r = (RULER as f32 / self.scale()).ceil() as i32;
        (r + MARGIN - self.scroll.0, r + MARGIN + TITLE - self.scroll.1)
    }

    /// A point on the surface (`area` is where the surface is, in the painter's pixels) in the form's design
    /// pixels (outside the form too).
    pub fn to_form(&self, area: Rect, x: i32, y: i32) -> (i32, i32) {
        let s = self.scale();
        let (ox, oy) = self.origin();
        (((x - area.x) as f32 / s).floor() as i32 - ox, ((y - area.y) as f32 / s).floor() as i32 - oy)
    }

    /// A point of the form in the painter's pixels.
    pub fn to_screen(&self, area: Rect, p: (i32, i32)) -> (i32, i32) {
        let s = self.scale();
        let (ox, oy) = self.origin();
        (area.x + ((p.0 + ox) as f32 * s).round() as i32, area.y + ((p.1 + oy) as f32 * s).round() as i32)
    }

    /// A rectangle of the form in the painter's pixels.
    pub fn rect_on_screen(&self, area: Rect, r: [i32; 4]) -> Rect {
        let (x0, y0) = self.to_screen(area, (r[0], r[1]));
        let (x1, y1) = self.to_screen(area, (r[0] + r[2], r[1] + r[3]));
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }

    /// How far from a handle a press still takes it, design pixels: a handle is the same size on the screen
    /// whatever the zoom.
    pub fn reach(&self) -> i32 {
        (((HANDLE / 2 + 1) as f32) / self.scale()).ceil() as i32
    }

    /// The room the form with its frame, margins and tray needs, design pixels (scrolled through when it
    /// is more than the surface has).
    pub fn content(&self, d: &Design) -> (i32, i32) {
        let [w, h] = d.shown_size();
        let tray = if d.form.control.iter().any(|c| c.kind.is_component()) { CHIP_GAP + CHIP_H } else { 0 };
        let r = (RULER as f32 / self.scale()).ceil() as i32;
        (r + MARGIN * 2 + w + HANDLE, r + MARGIN * 2 + TITLE + h + tray + HANDLE)
    }

    /// The scroll kept inside what there is to see in a surface `area` big.
    pub fn kept_in(&self, d: &Design, area: Rect) -> View {
        let s = self.scale();
        let (cw, ch) = self.content(d);
        let (vw, vh) = ((area.w as f32 / s) as i32, (area.h as f32 / s) as i32);
        View { scroll: (self.scroll.0.clamp(0, (cw - vw).max(0)), self.scroll.1.clamp(0, (ch - vh).max(0))), ..*self }
    }
}

/// The component tray's chips: each component's index and its rectangle, design pixels of the form (under
/// it, a row; a new row when one is full).
pub fn tray_chips(f: &FormFile, size: [i32; 2]) -> Vec<(usize, [i32; 4])> {
    let (mut x, mut y) = (0, size[1] + CHIP_GAP);
    let mut out = Vec::new();
    for (i, c) in f.control.iter().enumerate().filter(|(_, c)| c.kind.is_component()) {
        let w = c.id.chars().count() as i32 * 7 + 24;
        if x > 0 && x + w > size[0].max(200) {
            x = 0;
            y += CHIP_H + 6;
        }
        out.push((i, [x, y, w, CHIP_H]));
        x += w + 8;
    }
    out
}

/// The kind phai-surface draws for a Windows form's control and the class it adds - what phai-ui's drawn
/// forms give it (os/host.rs `surface_kind`); a kind not drawn on Linux yet is drawn as a framed panel with
/// its name, so it can still be chosen and moved.
fn surface_kind(k: Kind) -> (phai_surface::Kind, &'static str, bool) {
    use phai_surface::Kind as S;
    let (s, class) = match k {
        Kind::Label => (S::Label, "wrap"),
        Kind::Link => (S::Label, "wrap link"),
        Kind::Statusbar => (S::Label, "dim"),
        Kind::Button => (S::Button, ""),
        Kind::Edit | Kind::Masked | Kind::Number => (S::Edit, ""),
        Kind::Textarea | Kind::Rich => (S::Text, ""),
        Kind::Checkbox | Kind::Radio => (S::Check, ""),
        Kind::ListBox | Kind::CheckedList | Kind::List | Kind::Grid | Kind::Tree => (S::List, ""),
        Kind::Browser => (S::Label, "dim"),
        Kind::Combo => (S::Combo, ""),
        Kind::Group => (S::Panel, "card"),
        Kind::Panel | Kind::Flow | Kind::Table => (S::Panel, ""),
        Kind::Progress => (S::Progress, ""),
        Kind::Slider => (S::Slider, ""),
        Kind::Picture => (S::Picture, ""),
        Kind::Tabs => (S::Tabs, "pages"),
        Kind::Split => (S::Panel, "split"),
        // its name in quiet words, framed by the designer's layer
        _ => return (S::Label, "dim", false),
    };
    (s, class, true)
}

/// The anchor bits phai-surface keeps (left 1, top 2, right 4, bottom 8).
fn anchor_bits(words: Option<&str>) -> u8 {
    let mut bits = 0;
    for w in words.unwrap_or("").split([' ', ',', '|']).filter(|w| !w.is_empty()) {
        bits |= match w.to_ascii_lowercase().as_str() {
            "left" => 1,
            "top" => 2,
            "right" => 4,
            "bottom" => 8,
            "all" => 15,
            _ => 0,
        };
    }
    if bits == 0 {
        3
    } else {
        bits
    }
}

/// The form as phai-surface draws it, each control where `rects` says (moved or sized with a drag), and what
/// it shows (a text box's words, a tick, a tab control's page). The strings it lends are in `words`.
struct Drawn {
    words: Vec<String>,
    ids: Vec<usize>,
    live: Live,
}

fn drawn_form(d: &Design, rects: &[Option<[i32; 4]>]) -> Drawn {
    let f = &d.form;
    let mut words = Vec::new();
    let mut ids = Vec::new();
    let mut live = Live::default();
    for (i, c) in f.control.iter().enumerate() {
        if d.shown_rect(rects, i).is_none() {
            continue;
        }
        let (kind, class, known) = surface_kind(c.kind);
        let text = match (known, c.kind) {
            (false, _) => format!("{} ({})", c.id, c.kind.name()),
            (_, Kind::Edit | Kind::Masked | Kind::Number | Kind::Textarea | Kind::Rich) => c.word("placeholder").unwrap_or("").to_string(),
            _ => c.text.clone().unwrap_or_default(),
        };
        let class = format!("{} {class}", c.class.as_deref().unwrap_or("")).trim().to_string();
        match kind {
            phai_surface::Kind::Edit | phai_surface::Kind::Text => {
                live.edits.insert(c.id.clone(), phai_surface::Edit::new(c.text.clone().unwrap_or_default()));
            }
            phai_surface::Kind::Tabs => {
                live.tabs.insert(c.id.clone(), phai_surface::Tabs { names: c.tabs.clone(), shown: d.page_of_tabs(&c.id), ..Default::default() });
            }
            _ => {}
        }
        if c.checked == Some(true) {
            live.checked.insert(c.id.clone());
        }
        if c.enabled == Some(false) {
            live.off.insert(c.id.clone());
        }
        words.push(text);
        words.push(class);
        ids.push(i);
    }
    Drawn { words, ids, live }
}

/// The whole surface drawn into `area`: the canvas, the form as the program draws it, and the designer's own
/// layer over it.
pub fn draw(p: &mut dyn Painter, area: Rect, d: &Design, v: &View) {
    p.clip(Some(area));
    p.fill(area, CANVAS);
    let s = v.scale();
    let size = d.shown_size();
    let rects = d.rects_at(size);
    let form_r = v.rect_on_screen(area, [0, 0, size[0], size[1]]);
    // the window's frame: its shadow, its title bar with the form's title
    let title_r = v.rect_on_screen(area, [0, -TITLE, size[0], TITLE]);
    p.fill(Rect::new(form_r.x + 2, title_r.y + 3, form_r.w + 2, form_r.h + title_r.h + 1), rgba(0, 0, 0, 40));
    // the window as the program's is: the look's window colour behind its controls (Look 2's deep green when
    // none), its title in words that show on it
    let back = phai_surface::look::deep(255);
    let dark = { let (r, g, b) = ((back >> 16) & 0xff, (back >> 8) & 0xff, back & 0xff); r * 299 + g * 587 + b * 114 < 128_000 };
    p.fill(title_r, back);
    p.fill(Rect::new(title_r.x, title_r.bottom() - 1, title_r.w, 1), phai_surface::look::rim(60));
    p.clip(Some(clip_to(title_r, area)));
    let ts = 12.0 * s;
    let words = if dark { (236, 240, 238) } else { (32, 32, 32) };
    p.text(&d.form.form.title, ts, title_r.x + (10.0 * s) as i32, title_r.y + (title_r.h as f32 * 0.65) as i32, words, false);
    // the form as the program draws it, cut at its edges
    p.clip(Some(clip_to(form_r, area)));
    p.fill(form_r, back);
    {
        let drawn = drawn_form(d, &rects);
        let controls: Vec<Control> = drawn
            .ids
            .iter()
            .enumerate()
            .filter_map(|(k, i)| {
                let c = &d.form.control[*i];
                let r = d.shown_rect(&rects, *i)?;
                let (kind, _, _) = surface_kind(c.kind);
                Some(Control { kind, id: c.id.as_str(), text: drawn.words[k * 2].as_str(), bounds: r, anchor: anchor_bits(c.anchor.as_deref()), class: drawn.words[k * 2 + 1].as_str(), image: "", font_size: c.font_size.unwrap_or(0), bold: c.bold == Some(true), on_click: "" })
            })
            .collect();
        let form = Form { name: d.form.form.name.as_str(), title: d.form.form.title.as_str(), size, controls: &controls };
        let mut scaled = Scaled { inner: &mut *p, scale: s };
        // the form's inside in its own units: where the scaled painter puts it at form_r
        let at = Rect::new((form_r.x as f32 / s).round() as i32, (form_r.y as f32 / s).round() as i32, size[0], size[1]);
        phai_surface::draw(&mut scaled, &form, at, &drawn.live, None);
    }
    // the grid's dots, every few steps so they never crowd
    if d.snap_to_grid && d.grid > 1 {
        let mut step = d.grid;
        while (step as f32 * s) < 12.0 {
            step *= 2;
        }
        let view = clip_to(form_r, area);
        let first = v.to_form(area, view.x, view.y);
        let (gx0, gy0) = ((first.0.max(0) / step) * step, (first.1.max(0) / step) * step);
        let last = v.to_form(area, view.right(), view.bottom());
        let dot = if dark { rgba(255, 255, 255, 60) } else { rgba(0, 0, 0, 60) };
        let mut y = gy0;
        while y <= last.1.min(size[1]) {
            let mut x = gx0;
            while x <= last.0.min(size[0]) {
                let (sx, sy) = v.to_screen(area, (x, y));
                p.fill(Rect::new(sx, sy, 1, 1), dot);
                x += step;
            }
            y += step;
        }
    }
    // the snaplines across the form
    for (vertical, at) in &d.lines {
        let r = if *vertical { v.rect_on_screen(area, [*at, 0, 0, size[1]]) } else { v.rect_on_screen(area, [0, *at, size[0], 0]) };
        p.fill(Rect::new(r.x, r.y, r.w.max(1), r.h.max(1)), accent(255));
    }
    p.clip(Some(area));
    // the component tray under the form
    for (i, r) in tray_chips(&d.form, size) {
        let cr = v.rect_on_screen(area, r);
        let chosen = d.selection().contains(&i);
        p.fill(cr, if chosen { accent(255) } else { rgba(0, 0, 0, 60) });
        p.fill(cr.grow(-1), if chosen { 0xffe7_f3ef } else { WHITE });
        p.text(&d.form.control[i].id, 12.0 * s, cr.x + (8.0 * s) as i32, cr.y + (cr.h as f32 * 0.68) as i32, (32, 32, 32), false);
    }
    draw_layer(p, area, d, v, &rects);
    draw_rulers(p, area, v, size);
    p.clip(None);
}

fn clip_to(r: Rect, area: Rect) -> Rect {
    let x0 = r.x.max(area.x);
    let y0 = r.y.max(area.y);
    let x1 = r.right().min(area.right());
    let y1 = r.bottom().min(area.bottom());
    Rect::new(x0, y0, (x1 - x0).max(0), (y1 - y0).max(0))
}

/// A rectangle's edge, one pixel wide.
fn frame(p: &mut dyn Painter, r: Rect, c: u32) {
    p.fill(Rect::new(r.x, r.y, r.w, 1), c);
    p.fill(Rect::new(r.x, r.bottom() - 1, r.w, 1), c);
    p.fill(Rect::new(r.x, r.y, 1, r.h), c);
    p.fill(Rect::new(r.right() - 1, r.y, 1, r.h), c);
}

/// A handle: white inside, the accent round it, the screen's size whatever the zoom.
fn handle(p: &mut dyn Painter, x: i32, y: i32) {
    let r = Rect::new(x - HANDLE / 2, y - HANDLE / 2, HANDLE, HANDLE);
    p.fill(r, accent(255));
    p.fill(r.grow(-1), WHITE);
}

/// Where a control dragged from the Toolbox would land (`r`, in the form's pixels): softly filled, framed, as the band.
pub fn draw_ghost(p: &mut dyn Painter, area: Rect, v: &View, r: [i32; 4]) {
    let r = v.rect_on_screen(area, r);
    p.fill(r, accent(40));
    frame(p, r, accent(255));
}

/// The designer's own layer: the chosen control's frame and handles, the others' corners, the band, the
/// control being drawn, the form's own handles.
fn draw_layer(p: &mut dyn Painter, area: Rect, d: &Design, v: &View, rects: &[Option<[i32; 4]>]) {
    match d.drag {
        Drag::Band { from, to } => {
            let r = v.rect_on_screen(area, norm(from, to));
            p.fill(r, accent(40));
            frame(p, r, accent(255));
            return;
        }
        Drag::Create { from, to, .. } => {
            let r = v.rect_on_screen(area, norm(from, to));
            frame(p, r, accent(255));
            return;
        }
        _ => {}
    }
    // a kind not drawn on Linux yet: a frame round its name, so its place shows
    for (i, c) in d.form.control.iter().enumerate() {
        if !surface_kind(c.kind).2 && !c.kind.is_component() {
            if let Some(r) = d.shown_rect(rects, i) {
                frame(p, v.rect_on_screen(area, r), rgba(0, 0, 0, 90));
            }
        }
    }
    for i in d.also.iter().copied() {
        let Some(r) = d.shown_rect(rects, i) else { continue };
        let sr = v.rect_on_screen(area, r);
        for (x, y) in [(sr.x, sr.y), (sr.right(), sr.y), (sr.x, sr.bottom()), (sr.right(), sr.bottom())] {
            p.fill(Rect::new(x - 2, y - 2, 5, 5), accent(255));
        }
    }
    if let Some(i) = d.selected {
        let comp = d.form.control.get(i).is_some_and(|c| c.kind.is_component());
        if let (false, Some(r)) = (comp, d.shown_rect(rects, i)) {
            let sr = v.rect_on_screen(area, r);
            frame(p, sr.grow(1), accent(160));
            let docked = d.form.control[i].dock.as_deref().is_some_and(|x| x != "none");
            if !docked {
                for (x, y) in handle_points(r) {
                    let (sx, sy) = v.to_screen(area, (x, y));
                    handle(p, sx, sy);
                }
            }
        }
    } else {
        for (x, y) in form_handle_points(d.shown_size()) {
            let (sx, sy) = v.to_screen(area, (x, y));
            handle(p, sx + HANDLE / 2, sy + HANDLE / 2);
        }
    }
}

/// The rulers along the top and the left: a mark each 10 design pixels of the form, longer each 50, with its
/// number each 100 (each 50 from 200 %, each 200 under 75 %), only those in view.
fn draw_rulers(p: &mut dyn Painter, area: Rect, v: &View, size: [i32; 2]) {
    let s = v.scale();
    let back = 0xfff7_f7f8;
    let line = rgba(0, 0, 0, 90);
    let top = Rect::new(area.x, area.y, area.w, RULER.min(area.h));
    let left = Rect::new(area.x, area.y, RULER.min(area.w), area.h);
    p.fill(top, back);
    p.fill(left, back);
    p.fill(Rect::new(area.x, top.bottom() - 1, area.w, 1), line);
    p.fill(Rect::new(left.right() - 1, area.y, 1, area.h), line);
    let numbers = if s >= 2.0 { 50 } else if s < 0.75 { 200 } else { 100 };
    let mut tick = 10;
    while (tick as f32 * s) < 5.0 {
        tick *= 2;
    }
    let (fx0, fy0) = v.to_form(area, area.x + RULER, area.y + RULER);
    let (fx1, fy1) = v.to_form(area, area.right(), area.bottom());
    // across: from the form's left edge (0) on, as far as the form goes and the ruler shows
    p.clip(Some(Rect::new(area.x + RULER, area.y, (area.w - RULER).max(0), RULER)));
    let mut x = (fx0.max(0) / tick) * tick;
    while x <= fx1.min(size[0] + tick) {
        let (sx, _) = v.to_screen(area, (x, 0));
        let long = x % 50 == 0;
        let h = if x % numbers == 0 { RULER - 2 } else if long { 7 } else { 4 };
        p.fill(Rect::new(sx, top.bottom() - h, 1, h), line);
        if x % numbers == 0 {
            p.text(&x.to_string(), 9.0, sx + 2, area.y + 10, (80, 80, 80), false);
        }
        x += tick;
    }
    p.clip(Some(Rect::new(area.x, area.y + RULER, RULER, (area.h - RULER).max(0))));
    let mut y = (fy0.max(0) / tick) * tick;
    while y <= fy1.min(size[1] + tick) {
        let (_, sy) = v.to_screen(area, (0, y));
        let long = y % 50 == 0;
        let w = if y % numbers == 0 { RULER - 2 } else if long { 7 } else { 4 };
        p.fill(Rect::new(left.right() - w, sy, w, 1), line);
        if y % numbers == 0 {
            p.text(&y.to_string(), 9.0, area.x + 2, sy + 10, (80, 80, 80), false);
        }
        y += tick;
    }
    p.clip(Some(area));
}

/// The component in the tray under `p` (design pixels of the form).
pub fn tray_hit(d: &Design, p: (i32, i32)) -> Option<usize> {
    tray_chips(&d.form, d.shown_size()).into_iter().find(|(_, r)| p.0 >= r[0] && p.0 < r[0] + r[2] && p.1 >= r[1] && p.1 < r[1] + r[3]).map(|(i, _)| i)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use phai_form::Control as FormControl;

    /// A painter for other modules' tests (design_surface.rs).
    pub(crate) fn tests_painter() -> impl Painter {
        Kept::default()
    }

    /// A painter that keeps what it is asked to draw: its fills and its words.
    #[derive(Default)]
    struct Kept {
        fills: Vec<(Rect, u32)>,
        words: Vec<(String, i32, i32)>,
        clip: Option<Rect>,
    }

    impl Painter for Kept {
        fn fill(&mut self, r: Rect, color: u32) {
            if let Some(c) = self.clip {
                if !c.intersects(&r) {
                    return;
                }
            }
            self.fills.push((r, color));
        }
        fn round(&mut self, r: Rect, _radius: f32, paint: &mut dyn FnMut(i32, i32, f32) -> u32) {
            let c = paint(r.x, r.y, -2.0);
            self.fill(r, c);
        }
        fn glass(&mut self, r: Rect, _radius: f32, _dark: f32, _glow: f32) {
            self.fill(r, 0x8000_0000);
        }
        fn text(&mut self, s: &str, size: f32, x: i32, baseline: i32, _color: Rgb, _bold: bool) -> f32 {
            self.words.push((s.to_string(), x, baseline));
            s.chars().count() as f32 * size * 0.5
        }
        fn width(&mut self, s: &str, size: f32, _bold: bool) -> f32 {
            s.chars().count() as f32 * size * 0.5
        }
        fn icon(&mut self, _name: &str, _x: i32, _y: i32, _color: Rgb) {}
        fn clip(&mut self, r: Option<Rect>) {
            self.clip = r;
        }
    }

    fn one_button() -> Design {
        let mut f = FormFile::new("MainWindow");
        f.form.title = "หน้าต่างหลัก".into();
        let mut b = FormControl::new(Kind::Button, "ok", [40, 30, 75, 23]);
        b.text = Some("ตกลง".into());
        f.control.push(b);
        Design::new(f)
    }

    #[test]
    fn a_point_on_the_surface_is_the_same_point_of_the_form_at_every_zoom() {
        let area = Rect::new(100, 50, 900, 700);
        for z in ZOOMS {
            let v = View { zoom: z, scroll: (13, 7) };
            for p in [(0, 0), (40, 30), (115, 53), (-5, 400)] {
                let (sx, sy) = v.to_screen(area, p);
                let back = v.to_form(area, sx, sy);
                assert!((back.0 - p.0).abs() <= 1 && (back.1 - p.1).abs() <= 1, "zoom {z}: {p:?} -> ({sx}, {sy}) -> {back:?}");
            }
            assert!(v.reach() >= 1 && v.reach() <= 8, "zoom {z}: reach {}", v.reach());
        }
        assert_eq!(View::default().zoomed(1).zoom, 125);
        assert_eq!(View { zoom: 400, scroll: (0, 0) }.zoomed(1).zoom, 400);
        assert_eq!(View { zoom: 50, scroll: (0, 0) }.zoomed(-1).zoom, 50);
    }

    #[test]
    fn the_chosen_control_has_its_eight_handles_where_it_is_on_the_screen() {
        let mut d = one_button();
        d.select(Some(0));
        let area = Rect::new(0, 0, 800, 600);
        for z in [50, 100, 200, 400] {
            let v = View { zoom: z, scroll: (0, 0) };
            let mut k = Kept::default();
            draw(&mut k, area, &d, &v);
            let white_in_accent: Vec<Rect> = k.fills.iter().filter(|(r, c)| *c == WHITE && r.w == HANDLE - 2 && r.h == HANDLE - 2).map(|(r, _)| *r).collect();
            assert_eq!(white_in_accent.len(), 8, "zoom {z}");
            // the bottom-right handle is at the control's corner on the screen, and a press there takes it
            let (cx, cy) = v.to_screen(area, (115, 53));
            assert!(white_in_accent.iter().any(|r| r.contains(cx, cy)), "zoom {z}");
            let p = v.to_form(area, cx, cy);
            assert_eq!(d.hit_handle(&d.rects(), p, v.reach()), Some(4), "zoom {z}");
            // the form's words and the button's Thai words are drawn
            assert!(k.words.iter().any(|(w, _, _)| w == "หน้าต่างหลัก"), "zoom {z}");
            assert!(k.words.iter().any(|(w, _, _)| w == "ตกลง"), "zoom {z}: {:?}", k.words);
        }
    }

    #[test]
    fn a_drag_shows_its_band_its_new_control_and_its_snaplines() {
        let mut d = one_button();
        let area = Rect::new(0, 0, 800, 600);
        let v = View::default();
        d.press((200, 200), false, v.reach());
        d.drag_to((260, 240));
        let mut k = Kept::default();
        draw(&mut k, area, &d, &v);
        let band = v.rect_on_screen(area, [200, 200, 60, 40]);
        assert!(k.fills.iter().any(|(r, c)| *r == band && *c == accent(40)));
        d.release();
        // a button moved near the first's left edge snaps to it, with its line drawn
        d.tool = Some(Kind::Button);
        d.press((200, 100), false, v.reach());
        d.release();
        d.press((210, 105), false, v.reach());
        d.drag_to((52, 105));
        assert!(!d.lines.is_empty(), "snapped to the first button's edge");
        let mut k = Kept::default();
        draw(&mut k, area, &d, &v);
        assert!(k.fills.iter().any(|(_, c)| *c == accent(255)));
    }

    #[test]
    fn five_hundred_controls_draw_in_one_pass_and_only_what_is_in_view() {
        let mut f = FormFile::new("Big");
        f.form.size = [2000, 1500];
        for k in 0..500 {
            f.control.push(FormControl::new(Kind::Label, &format!("label{k}"), [(k % 25) * 80, (k / 25) * 60, 70, 20]));
        }
        let d = Design::new(f);
        let area = Rect::new(0, 0, 800, 600);
        for z in [50, 100, 400] {
            let t = std::time::Instant::now();
            let mut k = Kept::default();
            draw(&mut k, area, &d, &View { zoom: z, scroll: (0, 0) });
            // the grid's dots and rulers' marks never more than one each 12 screen pixels of the view
            assert!(k.fills.len() < 800 * 600 / 100 + 3000, "zoom {z}: {} fills", k.fills.len());
            assert!(t.elapsed().as_millis() < 2000, "zoom {z}: {:?}", t.elapsed());
        }
    }

    #[test]
    fn a_kind_not_drawn_on_linux_yet_is_still_shown_and_a_component_is_in_the_tray() {
        let mut f = FormFile::new("MainWindow");
        f.control.push(FormControl::new(Kind::Date, "date1", [10, 10, 150, 23]));
        f.control.push(FormControl::new(Kind::Timer, "timer1", [0, 0, 32, 32]));
        let mut d = Design::new(f);
        let mut k = Kept::default();
        let area = Rect::new(0, 0, 800, 600);
        let v = View::default();
        draw(&mut k, area, &d, &v);
        assert!(k.words.iter().any(|(w, _, _)| w.contains("date1")), "{:?}", k.words);
        assert!(k.words.iter().any(|(w, _, _)| w == "timer1"));
        let [x, y, _, _] = tray_chips(&d.form, d.shown_size())[0].1;
        assert_eq!(tray_hit(&d, (x + 2, y + 2)), Some(1));
        d.select(Some(1));
        assert_eq!(d.rects()[1], None);
    }
}
