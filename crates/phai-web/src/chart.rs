//! A chart on the page, as on Windows: columns, bars, lines, areas, a pie, a doughnut or
//! candlesticks, laid out and drawn by phai-chart - the same drawing as phai-ui's - on a
//! `<canvas>` filling the control. Its colours are the theme's: the control's own background
//! and words, and the page's `--muted`, `--border` and `--accent`. The mouse (or a finger) over
//! it shows the values there.

use std::cell::RefCell;
use std::collections::HashMap;

use phai_chart::{Across, Down, Rect, Rgba, Surface};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::CanvasRenderingContext2d;

pub use phai_chart::{nice_step, show_number, Data, Type};

use crate::paint::{self, PaintEventArgs};
use crate::win::{self, el, HWND};

thread_local! {
    static CHARTS: RefCell<HashMap<u32, phai_chart::Chart>> = RefCell::new(HashMap::new());
}

fn change(h: HWND, f: impl FnOnce(&mut phai_chart::Chart)) {
    CHARTS.with(|c| {
        if let Some(c) = c.borrow_mut().get_mut(&h.0) {
            f(c);
        }
    });
    paint::invalidate(h);
}

/// Control `h` (made by `form::control(.., "chart", ..)`) made a chart: empty until
/// [`set_data`] or [`set_data_text`] gives it a table.
pub fn chart(h: HWND) {
    CHARTS.with(|c| c.borrow_mut().insert(h.0, phai_chart::Chart::new()));
    paint::on_paint(h, move |e| draw(h, e));
    let Some(e) = el(h) else { return };
    // The mouse over it: the category there, its values in a box.
    let moved = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |m: web_sys::MouseEvent| {
        let (x, y) = (m.offset_x() as f32, m.offset_y() as f32);
        let k = CHARTS.with(|c| c.borrow().get(&h.0).and_then(|c| c.hit(x, y)));
        if CHARTS.with(|c| c.borrow().get(&h.0).map(|c| c.hot)) != Some(k) {
            change(h, |c| c.hot = k);
        }
    });
    let _ = e.add_event_listener_with_callback("mousemove", moved.as_ref().unchecked_ref());
    moved.forget();
    let left = Closure::<dyn FnMut()>::new(move || {
        if CHARTS.with(|c| c.borrow().get(&h.0).is_some_and(|c| c.hot.is_some())) {
            change(h, |c| c.hot = None);
        }
    });
    let _ = e.add_event_listener_with_callback("mouseleave", left.as_ref().unchecked_ref());
    left.forget();
}

/// What it draws - see [`Type::from_name`] for the names.
pub fn set_type(h: HWND, kind: &str) {
    change(h, |c| {
        c.kind = Type::from_name(kind);
        c.hot = None;
    });
}

/// The words over it; empty for none.
pub fn set_title(h: HWND, title: &str) {
    change(h, |c| c.title = title.to_string());
}

/// Whether each series' colour and name shows over it (the slices' beside a pie).
pub fn set_legend(h: HWND, on: bool) {
    change(h, |c| c.legend = on);
}

/// Its table, as rows of cells - the first row the headings.
pub fn set_data(h: HWND, rows: &[Vec<String>]) {
    set_data_text(h, &Data::text_of(rows));
}

/// Its table as text: a line a row, commas (or tabs) between the cells, the first line the
/// headings.
pub fn set_data_text(h: HWND, text: &str) {
    change(h, |c| {
        c.data = Data::parse(text);
        c.hot = None;
    });
}

/// Its table as text (as [`set_data_text`]) with its headings `heads` in place of the text's first
/// line: Studio's code gives them translated, one name at a time (each heading through the program's `t`).
pub fn set_data_heads(h: HWND, heads: &[&str], text: &str) {
    set_data_text(h, &Data::with_heads(text, heads));
}

/// A compass's shaded bearings, as words: `120-200` (more after commas; a range may cross north,
/// `350-10`); empty for none.
pub fn set_sectors(h: HWND, bearings: &str) {
    change(h, |c| c.sectors = phai_chart::parse_sectors(bearings));
}

/// A wind rose's speed bands' upper edges, as words: `5, 10, 20` (the last band above 20); empty:
/// those.
pub fn set_bins(h: HWND, edges: &str) {
    change(h, |c| c.bins = phai_chart::parse_bins(edges));
}

/// A wind rose's calm speed (below it, calm): `1`; empty: 1, `0`: never calm.
pub fn set_calm(h: HWND, speed: &str) {
    change(h, |c| c.calm = speed.trim().parse::<f64>().ok().filter(|v| v.is_finite()));
}

/// How a helideck's H is turned on a wind sock chart, degrees clockwise.
pub fn set_heading(h: HWND, degrees: &str) {
    change(h, |c| c.heading = degrees.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0));
}

/// A wind rose's sectors: 16 or 36 (4 to 72).
pub fn set_directions(h: HWND, n: &str) {
    change(h, |c| c.directions = n.trim().parse::<usize>().unwrap_or(0));
}

/// The value axis' lowest (`ValueMin`), as words: `0`; empty: from the values.
pub fn set_value_min(h: HWND, v: &str) {
    change(h, |c| c.value_min = phai_chart::number_or_none(v));
}

/// The value axis' highest (`ValueMax`), as words: `360`; empty: from the values.
pub fn set_value_max(h: HWND, v: &str) {
    change(h, |c| c.value_max = phai_chart::number_or_none(v));
}

/// The value axis' step between its lines (`ValueStep`), as words: `90`; empty: as many as fit.
pub fn set_value_step(h: HWND, v: &str) {
    change(h, |c| c.value_step = phai_chart::number_or_none(v).filter(|s| *s > 0.0));
}

/// Values that go round (`Wrap`), as words: `360` for directions - a line crossing north goes off
/// one edge and on at the other; empty: none.
pub fn set_wrap(h: HWND, v: &str) {
    change(h, |c| c.wrap = phai_chart::number_or_none(v).filter(|w| *w > 0.0));
}

/// Each point of a line marked, each series its own shape (`Markers`).
pub fn set_markers(h: HWND, on: bool) {
    change(h, |c| c.markers = on);
}

/// Where the legend is (`LegendDocking`): `top`, `right` or `bottom`.
pub fn set_legend_docking(h: HWND, at: &str) {
    change(h, |c| c.legend_at = phai_chart::Dock::from_name(at));
}

/// The table it shows now.
pub fn data(h: HWND) -> Data {
    CHARTS.with(|c| c.borrow().get(&h.0).map(|c| c.data.clone())).unwrap_or_default()
}

/// One more category at the end with its values; the first dropped past [`set_max_points`].
pub fn add_point(h: HWND, label: &str, values: &[f64]) {
    change(h, |c| c.add_point(label, values));
}

/// How many categories it keeps as points are added; 0 keeps them all.
pub fn set_max_points(h: HWND, n: usize) {
    change(h, |c| c.max_points = n);
}

/// Category `k` shown as the mouse over it would; `None` for none.
pub fn highlight(h: HWND, k: Option<usize>) {
    change(h, |c| c.hot = k.filter(|k| *k < c.data.labels.len()));
}

/// Every category taken out; the headings stay.
pub fn clear(h: HWND) {
    change(h, |c| c.clear());
}

/// A CSS colour as the browser gives it back (`rgb(1, 2, 3)`, `rgba(...)`) or as a theme writes
/// it (`#12855f`, `#fff`); `None` for anything else or a transparent one.
pub fn parse_color(s: &str) -> Option<Rgba> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let v = |i: usize, n: usize| u8::from_str_radix(&hex[i..i + n], 16).ok().map(|x| if n == 1 { x * 17 } else { x });
        return match hex.len() {
            3 => Some(Rgba::rgb(v(0, 1)?, v(1, 1)?, v(2, 1)?)),
            6 | 8 => Some(Rgba::rgb(v(0, 2)?, v(2, 2)?, v(4, 2)?)),
            _ => None,
        };
    }
    let inner = s.strip_prefix("rgba(").or_else(|| s.strip_prefix("rgb("))?.strip_suffix(')')?;
    let parts: Vec<f32> = inner.split([',', ' ', '/']).filter(|p| !p.is_empty()).filter_map(|p| p.trim().parse().ok()).collect();
    if parts.len() < 3 || parts.get(3).is_some_and(|a| *a == 0.0) {
        return None;
    }
    Some(Rgba::rgb(parts[0] as u8, parts[1] as u8, parts[2] as u8))
}

/// The theme's colours for chart `h`: its own background and words, the page's variables.
fn look(h: HWND) -> phai_chart::Look {
    let own = el(h).and_then(|e| win::window().get_computed_style(&e).ok().flatten());
    let get = |p: &str| own.as_ref().and_then(|s| s.get_property_value(p).ok()).and_then(|v| parse_color(&v));
    let root = win::document().document_element().and_then(|e| win::window().get_computed_style(&e).ok().flatten());
    let var = |name: &str| root.as_ref().and_then(|s| s.get_property_value(name).ok()).and_then(|v| parse_color(&v));
    let back = get("background-color").or_else(|| var("--surface")).unwrap_or(Rgba::rgb(255, 255, 255));
    let text = get("color").unwrap_or(Rgba::rgb(27, 27, 27));
    let dark = (back.r as u32 * 299 + back.g as u32 * 587 + back.b as u32 * 114) / 1000 < 128;
    phai_chart::Look::from_theme(back, text, var("--muted"), var("--border"), var("--accent"), dark)
}

fn draw(h: HWND, e: &PaintEventArgs) {
    let lk = look(h);
    let mut s = Canvas { cx: e.context(), font: e.font().to_string() };
    let all = Rect::new(0.0, 0.0, e.width as f32, e.height as f32);
    CHARTS.with(|c| {
        if let Some(c) = c.borrow_mut().get_mut(&h.0) {
            c.draw(&mut s, all, 1.0, &lk, &|w| crate::text::lines(w));
        }
    });
}

/// A chart's surface in the browser: a canvas' 2D context, in the control's own pixels.
struct Canvas<'a> {
    cx: &'a CanvasRenderingContext2d,
    font: String,
}

impl Canvas<'_> {
    fn set_font(&self, bold: bool) {
        let f = if bold { bold_font(&self.font) } else { self.font.clone() };
        self.cx.set_font(&f);
    }
}

/// A CSS font made bold: its weight, the first word, made 700.
fn bold_font(font: &str) -> String {
    match font.split_once(' ') {
        Some((w, rest)) if w.chars().all(|c| c.is_ascii_digit()) || w == "normal" || w == "bold" => format!("700 {rest}"),
        _ => format!("700 {font}"),
    }
}

/// The canvas's font (`400 13px Segoe UI`) at `size` pixels, bold or not: its size and weight
/// put in place, its family kept.
fn sized_font(font: &str, size: f32, bold: bool) -> String {
    let family: Vec<&str> = font.split_whitespace().skip_while(|w| !w.ends_with("px")).skip(1).collect();
    let family = if family.is_empty() { "sans-serif".to_string() } else { family.join(" ") };
    format!("{} {:.0}px {family}", if bold { 700 } else { 400 }, size)
}

/// `s` cut to fit `room` with an ellipsis, as Windows' DT_END_ELLIPSIS does.
fn fit(s: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    if width(s) <= room {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for n in (0..chars.len()).rev() {
        let t: String = chars[..n].iter().collect::<String>() + "…";
        if width(&t) <= room {
            return t;
        }
    }
    String::new()
}

impl Surface for Canvas<'_> {
    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.cx.set_fill_style_str(&c.css());
        self.cx.fill_rect(x as f64, y as f64, w as f64, h as f64);
    }

    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba, top_only: bool) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0) as f64;
        let (x, y, w, h) = (x as f64, y as f64, w as f64, h as f64);
        let cx = self.cx;
        cx.begin_path();
        cx.move_to(x + r, y);
        let _ = cx.arc_to(x + w, y, x + w, y + h, r);
        if top_only {
            cx.line_to(x + w, y + h);
            cx.line_to(x, y + h);
        } else {
            let _ = cx.arc_to(x + w, y + h, x, y + h, r);
            let _ = cx.arc_to(x, y + h, x, y, r);
        }
        let _ = cx.arc_to(x, y, x + w, y, r);
        cx.close_path();
        cx.set_fill_style_str(&c.css());
        cx.fill();
    }

    fn line(&mut self, pts: &[(f32, f32)], c: Rgba, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let cx = self.cx;
        cx.begin_path();
        cx.move_to(pts[0].0 as f64, pts[0].1 as f64);
        for p in &pts[1..] {
            cx.line_to(p.0 as f64, p.1 as f64);
        }
        cx.set_line_join("round");
        cx.set_line_width(width as f64);
        cx.set_stroke_style_str(&c.css());
        cx.stroke();
    }

    fn area(&mut self, pts: &[(f32, f32)], base: f32, top: f32, c: Rgba, faint: u8) {
        if pts.len() < 2 {
            return;
        }
        let cx = self.cx;
        cx.begin_path();
        cx.move_to(pts[0].0 as f64, pts[0].1 as f64);
        for p in &pts[1..] {
            cx.line_to(p.0 as f64, p.1 as f64);
        }
        cx.line_to(pts[pts.len() - 1].0 as f64, base as f64);
        cx.line_to(pts[0].0 as f64, base as f64);
        cx.close_path();
        let g = cx.create_linear_gradient(0.0, top as f64 - 1.0, 0.0, base as f64 + 1.0);
        let _ = g.add_color_stop(0.0, &c.css());
        let _ = g.add_color_stop(1.0, &c.alpha(faint).css());
        cx.set_fill_style_canvas_gradient(&g);
        cx.fill();
    }

    fn polygon(&mut self, pts: &[(f32, f32)], c: Rgba) {
        if pts.len() < 3 {
            return;
        }
        let cx = self.cx;
        cx.begin_path();
        cx.move_to(pts[0].0 as f64, pts[0].1 as f64);
        for p in &pts[1..] {
            cx.line_to(p.0 as f64, p.1 as f64);
        }
        cx.close_path();
        cx.set_fill_style_str(&c.css());
        cx.fill();
    }

    fn dot(&mut self, x: f32, y: f32, r: f32, c: Rgba) {
        let cx = self.cx;
        cx.begin_path();
        let _ = cx.arc(x as f64, y as f64, r.max(0.0) as f64, 0.0, std::f64::consts::TAU);
        cx.set_fill_style_str(&c.css());
        cx.fill();
    }

    fn pie(&mut self, x: f32, y: f32, d: f32, start: f32, sweep: f32, c: Rgba, edge: Rgba, edge_w: f32) {
        let cx = self.cx;
        let r = d as f64 / 2.0;
        let (mx, my) = (x as f64 + r, y as f64 + r);
        let (a, b) = ((start as f64).to_radians(), ((start + sweep) as f64).to_radians());
        cx.begin_path();
        cx.move_to(mx, my);
        let _ = cx.arc(mx, my, r, a, b);
        cx.close_path();
        cx.set_fill_style_str(&c.css());
        cx.fill();
        if edge_w > 0.0 {
            cx.set_line_join("round");
            cx.set_line_width(edge_w as f64);
            cx.set_stroke_style_str(&edge.css());
            cx.stroke();
        }
    }

    fn text(&mut self, s: &str, r: Rect, c: Rgba, bold: bool, across: Across, down: Down) {
        if s.is_empty() {
            return;
        }
        self.set_font(bold);
        let cx = self.cx;
        let s = fit(s, (r.right - r.left).max(0.0), |t| cx.measure_text(t).map(|m| m.width() as f32).unwrap_or(0.0));
        let (x, align) = match across {
            Across::Left => (r.left, "left"),
            Across::Center => ((r.left + r.right) / 2.0, "center"),
            Across::Right => (r.right, "right"),
        };
        let (y, base) = match down {
            Down::Top => (r.top, "top"),
            Down::Middle => ((r.top + r.bottom) / 2.0, "middle"),
            Down::Bottom => (r.bottom, "bottom"),
        };
        cx.set_text_align(align);
        cx.set_text_baseline(base);
        cx.set_fill_style_str(&c.css());
        let _ = cx.fill_text(&s, x as f64, y as f64);
    }

    fn text_width(&mut self, s: &str, bold: bool) -> f32 {
        self.set_font(bold);
        self.cx.measure_text(s).map(|m| m.width().ceil() as f32).unwrap_or(0.0)
    }

    fn big_text(&mut self, s: &str, r: Rect, c: Rgba, bold: bool, size: f32) {
        if s.is_empty() || size < 1.0 {
            return;
        }
        self.cx.set_font(&sized_font(&self.font, size, bold));
        self.cx.set_text_align("center");
        self.cx.set_text_baseline("middle");
        self.cx.set_fill_style_str(&c.css());
        let _ = self.cx.fill_text(s, ((r.left + r.right) / 2.0) as f64, ((r.top + r.bottom) / 2.0) as f64);
    }

    fn text_height(&mut self) -> f32 {
        self.set_font(false);
        self.cx.measure_text("Ag").map(|m| (m.font_bounding_box_ascent() + m.font_bounding_box_descent()).ceil() as f32).unwrap_or(16.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_as_the_browser_and_the_theme_write_them() {
        assert_eq!(parse_color("rgb(18, 133, 95)"), Some(Rgba::rgb(18, 133, 95)));
        assert_eq!(parse_color("rgba(1, 2, 3, 0.5)"), Some(Rgba::rgb(1, 2, 3)));
        assert_eq!(parse_color("rgba(0, 0, 0, 0)"), None, "transparent: none");
        assert_eq!(parse_color("#fff"), Some(Rgba::rgb(255, 255, 255)));
        assert_eq!(parse_color(" #12855f"), Some(Rgba::rgb(18, 133, 95)));
        assert_eq!(parse_color("red"), None);
    }

    #[test]
    fn words_cut_to_fit_and_made_bold() {
        let w = |s: &str| s.chars().count() as f32;
        assert_eq!(fit("Sales by branch", 20.0, w), "Sales by branch");
        assert_eq!(fit("Sales by branch", 6.0, w), "Sales…");
        assert_eq!(bold_font("400 14px \"Segoe UI\""), "700 14px \"Segoe UI\"");
        assert_eq!(bold_font("14px sans-serif"), "700 14px sans-serif");
    }
}
