//! A chart on a window, as WinForms' Chart control: columns, bars, lines, areas, a pie, a doughnut
//! or candlesticks, drawn with Windows' GDI+ so lines and circles are smooth. Its data is a table:
//! the first row names the columns - what the categories are, then each series - and each row
//! after it is a category and its values (`Month, Sales, Cost` / `Jan, 120, 80`). Candlesticks
//! take `Day, Open, High, Low, Close`. Points can be added while the program runs ([`add_point`]),
//! the oldest dropped past [`set_max_points`] - prices as they come in.
//!
//! How a chart is laid out and drawn is phai-chart's, the same for the web's `<canvas>`: here
//! is its surface on Windows (GDI+ shapes, GDI words) and its window.
//!
//! The mouse over it shows the values there: a line down the chart and a box with each series.

use std::sync::OnceLock;

use phai_chart::{Across, Down, Rect, Rgba, Surface};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{self, HDC, HFONT};
use windows::Win32::Graphics::GdiPlus as gp;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;

use crate::theme::{self, Color};
use crate::win;

pub use phai_chart::{nice_step, show_number, Data, Type};

struct Chart {
    chart: phai_chart::Chart,
    font: HFONT,
    bold: HFONT,
    tracking: bool,
}

fn state<'a>(h: HWND) -> Option<&'a mut Chart> {
    unsafe { win::state::<Chart>(h) }
}

fn repaint(h: HWND) {
    unsafe {
        let _ = Gdi::InvalidateRect(Some(h), None, false);
    }
}

/// A chart control, empty until [`set_data`] (or [`set_data_text`]) gives it a table.
pub fn chart(parent: HWND, id: i32, font: HFONT) -> HWND {
    startup();
    let class = win::register("PhaiChart", Some(proc_), None);
    let h = unsafe {
        wm::CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), PCWSTR::null(), wm::WS_CHILD | wm::WS_VISIBLE | wm::WS_CLIPSIBLINGS, 0, 0, 10, 10, Some(parent), Some(wm::HMENU(id as isize as *mut _)), Some(win::instance()), None).unwrap_or_default()
    };
    let bold = win::font(h, 0, true);
    win::set_state(h, Box::new(Chart { chart: phai_chart::Chart::new(), font, bold, tracking: false }));
    // the sheet knows it as `chart` (its .class and #id from the form): `chart { background; color;
    // border-color; accent-color }`
    win::register_kind(h, win::Kind::Chart);
    h
}

fn change(h: HWND, f: impl FnOnce(&mut phai_chart::Chart)) {
    if let Some(c) = state(h) {
        f(&mut c.chart);
        repaint(h);
    }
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
    state(h).map(|c| c.chart.data.clone()).unwrap_or_default()
}

/// One more category at the end - a day, a second - with its values; the first dropped when there
/// are more than [`set_max_points`] allows.
pub fn add_point(h: HWND, label: &str, values: &[f64]) {
    change(h, |c| c.add_point(label, values));
}

/// How many categories it keeps as points are added; 0 keeps them all.
pub fn set_max_points(h: HWND, n: usize) {
    if let Some(c) = state(h) {
        c.chart.max_points = n;
    }
}

/// Category `k` shown as the mouse over it would - its values in a box; `None` for none. A
/// program can point at the row chosen in a grid, say.
pub fn highlight(h: HWND, k: Option<usize>) {
    change(h, |c| c.hot = k.filter(|k| *k < c.data.labels.len()));
}

/// Every category taken out; the headings stay.
pub fn clear(h: HWND) {
    change(h, |c| c.clear());
}

// --- GDI+ ----------------------------------------------------------------------------------------

/// GDI+ started once for the program.
fn startup() {
    static TOKEN: OnceLock<usize> = OnceLock::new();
    TOKEN.get_or_init(|| {
        let mut token = 0usize;
        let input = gp::GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() };
        unsafe {
            let _ = gp::GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        }
        token
    });
}

fn argb(c: Rgba) -> u32 {
    ((c.a as u32) << 24) | ((c.r as u32) << 16) | ((c.g as u32) << 8) | c.b as u32
}

fn rgba(c: Color) -> Rgba {
    Rgba { r: c.r, g: c.g, b: c.b, a: 255 }
}

/// A chart's surface on Windows: shapes smooth with GDI+, words with GDI as every control's are.
struct Canvas {
    g: *mut gp::GpGraphics,
    dc: HDC,
    font: HFONT,
    bold: HFONT,
}

impl Canvas {
    fn on(dc: HDC, font: HFONT, bold: HFONT) -> Canvas {
        let mut g = std::ptr::null_mut();
        unsafe {
            gp::GdipCreateFromHDC(dc, &mut g);
            gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
        }
        Canvas { g, dc, font, bold }
    }

    fn brush(&self, c: Rgba, f: impl FnOnce(*mut gp::GpBrush)) {
        unsafe {
            let mut b = std::ptr::null_mut();
            gp::GdipCreateSolidFill(argb(c), &mut b);
            f(b as *mut gp::GpBrush);
            gp::GdipDeleteBrush(b as *mut gp::GpBrush);
        }
    }

    fn words(&self, s: &str, r: &mut RECT, c: Rgba, bold: bool, flags: Gdi::DRAW_TEXT_FORMAT) {
        unsafe {
            let old = Gdi::SelectObject(self.dc, if bold { self.bold } else { self.font }.into());
            Gdi::SetBkMode(self.dc, Gdi::TRANSPARENT);
            Gdi::SetTextColor(self.dc, COLORREF(Color::rgb(c.r, c.g, c.b).colorref()));
            let mut w: Vec<u16> = s.encode_utf16().collect();
            win::draw_text_w(self.dc, &mut w, r, flags | Gdi::DT_NOPREFIX);
            Gdi::SelectObject(self.dc, old);
        }
    }
}

impl Surface for Canvas {
    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        // On whole pixels and solid - the background, the lines across: GDI's, crisp (GDI+'s
        // smoothing would blur their edges into the pixels beside them).
        if c.a == 255 && [x, y, w, h].iter().all(|v| v.fract() == 0.0) {
            let r = RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 };
            win::fill(self.dc, &r, Color::rgb(c.r, c.g, c.b));
            return;
        }
        self.brush(c, |b| unsafe {
            gp::GdipFillRectangle(self.g, b, x, y, w, h);
        });
    }

    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba, top_only: bool) {
        let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
        if r < 0.5 {
            return self.fill_rect(x, y, w, h, c);
        }
        unsafe {
            let mut p = std::ptr::null_mut();
            gp::GdipCreatePath(gp::FillModeAlternate, &mut p);
            let d = r * 2.0;
            gp::GdipAddPathArc(p, x, y, d, d, 180.0, 90.0);
            gp::GdipAddPathArc(p, x + w - d, y, d, d, 270.0, 90.0);
            if top_only {
                gp::GdipAddPathLine(p, x + w, y + r, x + w, y + h);
                gp::GdipAddPathLine(p, x + w, y + h, x, y + h);
            } else {
                gp::GdipAddPathArc(p, x + w - d, y + h - d, d, d, 0.0, 90.0);
                gp::GdipAddPathArc(p, x, y + h - d, d, d, 90.0, 90.0);
            }
            gp::GdipClosePathFigure(p);
            self.brush(c, |b| {
                gp::GdipFillPath(self.g, b, p);
            });
            gp::GdipDeletePath(p);
        }
    }

    fn line(&mut self, pts: &[(f32, f32)], c: Rgba, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let pts: Vec<gp::PointF> = pts.iter().map(|p| gp::PointF { X: p.0, Y: p.1 }).collect();
        unsafe {
            let mut pen = std::ptr::null_mut();
            gp::GdipCreatePen1(argb(c), width, gp::UnitPixel, &mut pen);
            gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
            gp::GdipDrawLines(self.g, pen, pts.as_ptr(), pts.len() as i32);
            gp::GdipDeletePen(pen);
        }
    }

    fn area(&mut self, pts: &[(f32, f32)], base: f32, top: f32, c: Rgba, faint: u8) {
        if pts.len() < 2 {
            return;
        }
        let mut poly: Vec<gp::PointF> = pts.iter().map(|p| gp::PointF { X: p.0, Y: p.1 }).collect();
        poly.push(gp::PointF { X: pts[pts.len() - 1].0, Y: base });
        poly.push(gp::PointF { X: pts[0].0, Y: base });
        unsafe {
            let rect = gp::RectF { X: pts[0].0, Y: top - 1.0, Width: (pts[pts.len() - 1].0 - pts[0].0).max(1.0), Height: (base - top).max(1.0) + 2.0 };
            let mut b = std::ptr::null_mut();
            gp::GdipCreateLineBrushFromRect(&rect, argb(c), argb(c.alpha(faint)), gp::LinearGradientModeVertical, gp::WrapModeTile, &mut b);
            gp::GdipFillPolygon(self.g, b as *mut gp::GpBrush, poly.as_ptr(), poly.len() as i32, gp::FillModeAlternate);
            gp::GdipDeleteBrush(b as *mut gp::GpBrush);
        }
    }

    fn polygon(&mut self, pts: &[(f32, f32)], c: Rgba) {
        if pts.len() < 3 {
            return;
        }
        let poly: Vec<gp::PointF> = pts.iter().map(|p| gp::PointF { X: p.0, Y: p.1 }).collect();
        self.brush(c, |b| unsafe {
            gp::GdipFillPolygon(self.g, b, poly.as_ptr(), poly.len() as i32, gp::FillModeAlternate);
        });
    }

    fn dot(&mut self, x: f32, y: f32, r: f32, c: Rgba) {
        self.brush(c, |b| unsafe {
            gp::GdipFillEllipse(self.g, b, x - r, y - r, r * 2.0, r * 2.0);
        });
    }

    fn pie(&mut self, x: f32, y: f32, d: f32, start: f32, sweep: f32, c: Rgba, edge: Rgba, edge_w: f32) {
        self.brush(c, |b| unsafe {
            gp::GdipFillPie(self.g, b, x, y, d, d, start, sweep);
        });
        if edge_w > 0.0 {
            unsafe {
                let mut pen = std::ptr::null_mut();
                gp::GdipCreatePen1(argb(edge), edge_w, gp::UnitPixel, &mut pen);
                gp::GdipSetPenLineJoin(pen, gp::LineJoinRound);
                gp::GdipDrawPie(self.g, pen, x, y, d, d, start, sweep);
                gp::GdipDeletePen(pen);
            }
        }
    }

    fn text(&mut self, s: &str, r: Rect, c: Rgba, bold: bool, across: Across, down: Down) {
        if s.is_empty() {
            return;
        }
        let mut rc = RECT { left: r.left.round() as i32, top: r.top.round() as i32, right: r.right.round() as i32, bottom: r.bottom.round() as i32 };
        let a = match across {
            Across::Left => Gdi::DT_LEFT,
            Across::Center => Gdi::DT_CENTER,
            Across::Right => Gdi::DT_RIGHT,
        };
        let d = match down {
            Down::Top => Gdi::DT_TOP,
            Down::Middle => Gdi::DT_VCENTER,
            Down::Bottom => Gdi::DT_BOTTOM,
        };
        self.words(s, &mut rc, c, bold, a | d | Gdi::DT_SINGLELINE | Gdi::DT_END_ELLIPSIS);
    }

    fn big_text(&mut self, s: &str, r: Rect, c: Rgba, bold: bool, size: f32) {
        if s.is_empty() || size < 1.0 {
            return;
        }
        // the chart's own typeface at `size` pixels, made for these words and let go after
        unsafe {
            let mut lf = Gdi::LOGFONTW::default();
            Gdi::GetObjectW(self.font.into(), std::mem::size_of::<Gdi::LOGFONTW>() as i32, Some(&mut lf as *mut _ as *mut _));
            lf.lfHeight = -(size.round() as i32);
            lf.lfWidth = 0;
            lf.lfWeight = if bold { 700 } else { 400 };
            let big = Gdi::CreateFontIndirectW(&lf);
            let old = Gdi::SelectObject(self.dc, big.into());
            Gdi::SetBkMode(self.dc, Gdi::TRANSPARENT);
            Gdi::SetTextColor(self.dc, COLORREF(Color::rgb(c.r, c.g, c.b).colorref()));
            let mut rc = RECT { left: r.left.round() as i32, top: r.top.round() as i32, right: r.right.round() as i32, bottom: r.bottom.round() as i32 };
            let mut w: Vec<u16> = s.encode_utf16().collect();
            win::draw_text_w(self.dc, &mut w, &mut rc, Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_SINGLELINE | Gdi::DT_NOPREFIX);
            Gdi::SelectObject(self.dc, old);
            let _ = Gdi::DeleteObject(big.into());
        }
    }

    fn text_width(&mut self, s: &str, bold: bool) -> f32 {
        let mut r = RECT::default();
        self.words(s, &mut r, Rgba::default(), bold, Gdi::DT_CALCRECT | Gdi::DT_SINGLELINE);
        (r.right - r.left) as f32
    }

    fn text_height(&mut self) -> f32 {
        let mut r = RECT::default();
        self.words("Ag", &mut r, Rgba::default(), false, Gdi::DT_CALCRECT | Gdi::DT_SINGLELINE);
        (r.bottom - r.top) as f32
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            gp::GdipDeleteGraphics(self.g);
        }
    }
}

// --- drawing -------------------------------------------------------------------------------------

/// The series' colours: the theme's accent first, then colours apart from it and each other.
pub fn palette() -> Vec<Color> {
    phai_chart::palette(theme::current().var_color("--accent").map(rgba)).into_iter().map(|c| Color::rgb(c.r, c.g, c.b)).collect()
}

/// The colours for a chart on `h`: what the sheet says of it (`chart`, its class, its id: its
/// `background`, `color`, `border-color` for its lines, `accent-color` for its first series), the
/// window's and the theme's for the rest.
fn look(h: HWND) -> phai_chart::Look {
    let cur = theme::current();
    let v = |name: &str| cur.var_color(name).map(rgba);
    let st = win::style_of(h, win::Kind::Chart, theme::State::default());
    let back = st.background.map(rgba).unwrap_or_else(|| rgba(win::window_background_for(h)));
    let text = st.color.map(rgba).unwrap_or_else(|| rgba(win::window_text_for(h)));
    let dark = st.background.map_or(cur.is_dark(), |b| b.is_dark());
    phai_chart::Look::from_theme(back, text, v("--muted").filter(|_| st.color.is_none()), st.border_color.map(rgba).or(v("--border")), st.accent_color.map(rgba).or(v("--accent")), dark)
}

fn paint(h: HWND, dc: HDC, r: RECT) {
    let Some(c) = state(h) else { return };
    let lk = look(h);
    let mut canvas = Canvas::on(dc, c.font, c.bold);
    let scale = win::dpi(h) as f32 / 96.0;
    c.chart.draw(&mut canvas, Rect::new(r.left as f32, r.top as f32, r.right as f32, r.bottom as f32), scale, &lk, &|w| crate::text::lines(w));
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        wm::WM_ERASEBKGND => LRESULT(1),
        wm::WM_SIZE => {
            repaint(h);
            LRESULT(0)
        }
        wm::WM_PAINT => unsafe {
            let mut ps = Gdi::PAINTSTRUCT::default();
            let screen = Gdi::BeginPaint(h, &mut ps);
            let buf = win::off_screen(h, screen);
            let mut r = RECT::default();
            let _ = wm::GetClientRect(h, &mut r);
            paint(h, buf.dc, r);
            drop(buf);
            let _ = Gdi::EndPaint(h, &ps);
            LRESULT(0)
        },
        wm::WM_MOUSEMOVE => {
            let (x, y) = win::point_of(l);
            if let Some(c) = state(h) {
                if !c.tracking {
                    let mut tme = km::TRACKMOUSEEVENT { cbSize: std::mem::size_of::<km::TRACKMOUSEEVENT>() as u32, dwFlags: km::TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    unsafe {
                        let _ = km::TrackMouseEvent(&mut tme);
                    }
                    c.tracking = true;
                }
                let k = c.chart.hit(x as f32, y as f32);
                if k != c.chart.hot {
                    c.chart.hot = k;
                    repaint(h);
                }
            }
            LRESULT(0)
        }
        0x02A3 /* WM_MOUSELEAVE */ => {
            if let Some(c) = state(h) {
                c.tracking = false;
                if c.chart.hot.take().is_some() {
                    repaint(h);
                }
            }
            LRESULT(0)
        }
        wm::WM_NCDESTROY => {
            if let Some(c) = unsafe { win::take_state::<Chart>(h) } {
                let _ = unsafe { Gdi::DeleteObject(c.bold.into()) };
            }
            // its entry in the sheet's map goes with it (a window made and closed again and again)
            win::forget_kind(h);
            win::def(h, msg, w, l)
        }
        _ => win::def(h, msg, w, l),
    }
}
