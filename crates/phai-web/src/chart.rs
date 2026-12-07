//! A chart on the page, as on Windows: columns, bars, lines, areas, a pie, a doughnut or
//! candlesticks, laid out and drawn by phai-chart - the same drawing as phai-ui's - on a
//! `<canvas>` filling the control. Its colours are the theme's: the control's own background
//! and words, and the page's `--muted`, `--border` and `--accent`. The mouse (or a finger) over
//! it shows the values there. As on Windows: a drag zooms in (the wheel too), the middle button
//! or Ctrl with a drag moves along, a double-click shows all, a click on a name in the legend
//! hides or shows its series, a right-click (a long press) opens its menu - copy, save as PNG,
//! SVG or CSV (downloaded), print, show all - and every setting is [`set`] by its `.phf` name.

use std::cell::RefCell;
use std::collections::HashMap;

use phai_chart::{Across, Down, Rect, Rgba, Surface};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::CanvasRenderingContext2d;

pub use phai_chart::{nice_step, show_number, Data, Type};
/// The settings a series has of its own ([`set_series`]), each with what it takes.
pub use phai_chart::style::STYLE_NAMES as SERIES_NAMES;
/// The chart's settings [`set`] knows, and each axis' after its letter (`x_`, `y_`, `y2_`).
pub use phai_chart::{AXIS_NAMES, NAMES};

use crate::paint::{self, PaintEventArgs};
use crate::win::{self, el, HWND};

thread_local! {
    static CHARTS: RefCell<HashMap<u32, phai_chart::Chart>> = RefCell::new(HashMap::new());
    /// Charts drawn on the page once, and when each one's growing in began (`performance.now()`).
    static SHOWN: RefCell<HashMap<u32, Option<f64>>> = RefCell::new(HashMap::new());
}

fn now() -> f64 {
    win::window().performance().map_or(0.0, |p| p.now())
}

/// Its marks grow in from nothing over its CSS `transition` (`chart { transition: 400ms ease-out }`),
/// as on Windows: as it is first drawn with a table, and when a new table or kind is given. Not
/// when the transition is none or the person asked for less motion (`prefers-reduced-motion`),
/// nor for a point added.
fn grow_in(h: HWND) {
    let (ms, _) = transition(h);
    let calm = win::window().match_media("(prefers-reduced-motion: reduce)").ok().flatten().is_some_and(|m| m.matches());
    let has_data = CHARTS.with(|c| c.borrow().get(&h.0).is_some_and(|c| !c.data.labels.is_empty()));
    let start = (ms > 0.0 && !calm && has_data).then(now);
    SHOWN.with(|s| s.borrow_mut().insert(h.0, start));
    CHARTS.with(|c| {
        if let Some(c) = c.borrow_mut().get_mut(&h.0) {
            c.grow = if start.is_some() { 0.0 } else { 1.0 };
        }
    });
}

/// After a new table or kind: it grows in again, once it has been on the page.
fn grow_again(h: HWND) {
    if SHOWN.with(|s| s.borrow().contains_key(&h.0)) {
        grow_in(h);
        paint::invalidate(h);
    }
}

/// Its CSS transition: how long, milliseconds (the longest of a list), and how it moves.
fn transition(h: HWND) -> (f64, String) {
    let style = el(h).and_then(|e| win::window().get_computed_style(&e).ok().flatten());
    let get = |p: &str| style.as_ref().and_then(|s| s.get_property_value(p).ok()).unwrap_or_default();
    let ms = get("transition-duration")
        .split(',')
        .filter_map(|d| {
            let d = d.trim();
            d.strip_suffix("ms").and_then(|n| n.parse::<f64>().ok()).or_else(|| d.strip_suffix('s').and_then(|n| n.parse::<f64>().ok()).map(|s| s * 1000.0))
        })
        .fold(0.0, f64::max);
    (ms.min(10_000.0), get("transition-timing-function").split(',').next().unwrap_or("ease").trim().to_string())
}

/// How far along at `t` (0 to 1), as the theme's easings move on Windows.
fn ease(kind: &str, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match kind {
        "linear" => t,
        "ease-in" => t * t * t,
        "ease-out" => 1.0 - (1.0 - t).powi(3),
        _ if t < 0.5 => 4.0 * t * t * t,
        _ => 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0,
    }
}

/// How far grown it is drawn now; the next frame asked for while it grows.
fn growing(h: HWND) {
    if !SHOWN.with(|s| s.borrow().contains_key(&h.0)) {
        // first drawn on the page: it grows in, if its CSS asks
        grow_in(h);
    }
    let Some(start) = SHOWN.with(|s| s.borrow().get(&h.0).copied().flatten()) else { return };
    let (ms, kind) = transition(h);
    let t = if ms > 0.0 { ((now() - start) / ms) as f32 } else { 1.0 };
    let grow = if t >= 1.0 { 1.0 } else { ease(&kind, t) };
    if t >= 1.0 {
        SHOWN.with(|s| s.borrow_mut().insert(h.0, None));
    } else {
        paint::invalidate(h);
    }
    CHARTS.with(|c| {
        if let Some(c) = c.borrow_mut().get_mut(&h.0) {
            c.grow = grow;
        }
    });
}

fn change(h: HWND, f: impl FnOnce(&mut phai_chart::Chart)) {
    CHARTS.with(|c| {
        if let Some(c) = c.borrow_mut().get_mut(&h.0) {
            f(c);
        }
    });
    paint::invalidate(h);
}

/// `f` on the chart; drawn again when it says so.
fn with(h: HWND, f: impl FnOnce(&mut phai_chart::Chart) -> bool) -> bool {
    let (again, told) = CHARTS.with(|c| c.borrow_mut().get_mut(&h.0).map(|c| (f(c), c.take_happened()))).unwrap_or((false, vec![]));
    if again {
        paint::invalidate(h);
    }
    // the program's events last, once the chart is let go: its handler may change it again
    for t in told {
        let name = match t {
            phai_chart::Happened::PointClicked { series, index } => {
                LAST.with(|l| l.borrow_mut().entry(h.0).or_default().0 = (series, index));
                POINT_EVENT
            }
            phai_chart::Happened::ZoomChanged => ZOOM_EVENT,
            phai_chart::Happened::SeriesToggled(k) => {
                LAST.with(|l| l.borrow_mut().entry(h.0).or_default().1 = k);
                SERIES_EVENT
            }
        };
        if let (Some(e), Ok(ev)) = (el(h), web_sys::Event::new(name)) {
            let _ = e.dispatch_event(&ev);
        }
    }
    again
}

/// A point, column or slice clicked: phai-web's own event, its point read with [`point_args`].
pub const POINT_EVENT: &str = "phai-point";
/// Zoomed in, moved along or shown all again by the user.
pub const ZOOM_EVENT: &str = "phai-zoom";
/// A series hidden or shown by a click on its name in the legend: [`series_args`].
pub const SERIES_EVENT: &str = "phai-series";

thread_local! {
    /// Each chart's last point clicked and last series toggled, for the events' arguments.
    static LAST: RefCell<HashMap<u32, ((usize, usize), usize)>> = RefCell::new(HashMap::new());
}

/// The point PointClicked was about.
pub fn point_args(h: HWND) -> crate::events::PointEventArgs {
    let (series, index) = LAST.with(|l| l.borrow().get(&h.0).map(|x| x.0)).unwrap_or_default();
    crate::events::PointEventArgs { series, index }
}

/// The series SeriesToggled was about.
pub fn series_args(h: HWND) -> crate::events::ItemEventArgs {
    crate::events::ItemEventArgs { index: LAST.with(|l| l.borrow().get(&h.0).map(|x| x.1)).unwrap_or_default() }
}

fn read<R>(h: HWND, f: impl FnOnce(&phai_chart::Chart) -> R) -> Option<R> {
    CHARTS.with(|c| c.borrow().get(&h.0).map(f))
}

/// Where a mouse event is on control `h`, in its own pixels.
fn at(h: HWND, m: &web_sys::MouseEvent) -> (f32, f32) {
    match el(h) {
        Some(e) => {
            let r = e.get_bounding_client_rect();
            ((m.client_x() as f64 - r.left()) as f32, (m.client_y() as f64 - r.top()) as f32)
        }
        None => (m.offset_x() as f32, m.offset_y() as f32),
    }
}

fn listen<E: wasm_bindgen::convert::FromWasmAbi + 'static>(target: &web_sys::EventTarget, name: &str, f: impl FnMut(E) + 'static) {
    let c = Closure::<dyn FnMut(E)>::new(f);
    let _ = target.add_event_listener_with_callback(name, c.as_ref().unchecked_ref());
    c.forget();
}

/// Control `h` (made by `form::control(.., "chart", ..)`) made a chart: empty until
/// [`set_data`] or [`set_data_text`] gives it a table.
pub fn chart(h: HWND) {
    CHARTS.with(|c| c.borrow_mut().insert(h.0, phai_chart::Chart::new()));
    paint::on_paint(h, move |e| draw(h, e));
    let Some(e) = el(h) else { return };
    // the canvas keeps inside its box's round corners (`border-radius`), which the browser draws
    if let Ok(Some(c)) = e.query_selector(":scope > canvas.phai-paint") {
        let _ = c.unchecked_into::<web_sys::HtmlElement>().style().set_property("border-radius", "inherit");
    }
    let target: &web_sys::EventTarget = e.as_ref();
    // The mouse over it: the category there, its values in a box; a drag going on.
    listen(target, "mousemove", move |m: web_sys::MouseEvent| {
        if read(h, |c| c.drag.is_none()).unwrap_or(true) {
            let (x, y) = at(h, &m);
            with(h, |c| c.hover(x, y));
        }
    });
    listen(target, "mouseleave", move |_: web_sys::MouseEvent| {
        with(h, |c| c.leave());
    });
    listen(target, "mousedown", move |m: web_sys::MouseEvent| {
        if m.button() > 1 {
            return;
        }
        let (x, y) = at(h, &m);
        let pan = m.button() == 1 || m.ctrl_key();
        with(h, |c| c.press(x, y, pan));
        if read(h, |c| c.drag.is_some()).unwrap_or(false) {
            // no text chosen, no page scrolled while dragging
            m.prevent_default();
        }
    });
    // A drag goes on outside it until the button is let go: the page hears where the mouse is.
    let page: web_sys::EventTarget = win::window().into();
    listen(&page, "mousemove", move |m: web_sys::MouseEvent| {
        if read(h, |c| c.drag.is_some()).unwrap_or(false) {
            let (x, y) = at(h, &m);
            with(h, |c| c.hover(x, y));
        }
    });
    // let go on it: a click (a point told) or a drag's end; then the page's, for a drag let go outside
    listen(target, "mouseup", move |m: web_sys::MouseEvent| {
        let (x, y) = at(h, &m);
        with(h, |c| c.release(x, y));
    });
    listen(&page, "mouseup", move |m: web_sys::MouseEvent| {
        if read(h, |c| c.drag.is_some()).unwrap_or(false) {
            let (x, y) = at(h, &m);
            with(h, |c| c.release(x, y));
        }
    });
    listen(target, "dblclick", move |_: web_sys::MouseEvent| {
        with(h, |c| c.reset_by_user());
    });
    listen(target, "wheel", move |w: web_sys::WheelEvent| {
        let (x, y) = at(h, &w);
        // a notch is about 100 pixels in a browser; a touchpad's turns are finer
        let px = match w.delta_mode() {
            1 => w.delta_y() * 33.0,
            2 => w.delta_y() * 400.0,
            _ => w.delta_y(),
        };
        let turn = (-px / 100.0).clamp(-3.0, 3.0) as f32;
        if with(h, |c| c.wheel(x, y, turn)) {
            // the chart zoomed: the page does not scroll as well
            w.prevent_default();
        }
    });
    listen(target, "keydown", move |k: web_sys::KeyboardEvent| {
        if k.key() == "Escape" {
            with(h, |c| {
                let dragging = c.drag.take().is_some();
                c.reset_by_user() || dragging
            });
        }
    });
    let items = vec![
        item(ID_COPY, "Copy picture"),
        item(ID_COPY_DATA, "Copy data"),
        crate::menu::Item { separator: true, ..Default::default() },
        item(ID_PNG, "Save as PNG..."),
        item(ID_SVG, "Save as SVG..."),
        item(ID_CSV, "Save data as CSV..."),
        crate::menu::Item { separator: true, ..Default::default() },
        item(ID_PRINT, "Print..."),
        crate::menu::Item { separator: true, ..Default::default() },
        item(ID_ALL, "Show all"),
    ];
    crate::menu::context_menu(
        h,
        h,
        items,
        move || {
            // nothing of it when the form turned the menu off; Show all only when zoomed in
            let (on, zoomed) = read(h, |c| (c.menu, c.zoomed())).unwrap_or((false, false));
            for id in [ID_COPY, ID_COPY_DATA, ID_PNG, ID_SVG, ID_CSV, ID_PRINT] {
                crate::popup::set_visible(h, id, on);
            }
            crate::popup::set_visible(h, ID_ALL, on && zoomed);
            with(h, |c| c.leave());
        },
        move |id: &String| command(h, id),
    );
}

const ID_COPY: &str = "chart_copy";
const ID_COPY_DATA: &str = "chart_copy_data";
const ID_PNG: &str = "chart_png";
const ID_SVG: &str = "chart_svg";
const ID_CSV: &str = "chart_csv";
const ID_PRINT: &str = "chart_print";
const ID_ALL: &str = "chart_all";

fn item(id: &'static str, label: &'static str) -> crate::menu::Item {
    crate::menu::Item { id, label: crate::text::t(label), ..Default::default() }
}

fn command(h: HWND, id: &str) {
    match id {
        ID_COPY => copy(h),
        ID_COPY_DATA => copy_data(h),
        ID_PNG => export_png(h, ""),
        ID_SVG => export_svg(h, ""),
        ID_CSV => export_csv(h, ""),
        ID_PRINT => print(h),
        ID_ALL => {
            with(h, |c| c.reset_by_user());
        }
        _ => {}
    }
}

/// One setting by its `.phf` name and its value as words (`y_min`, `"0"`; `palette`, `"pastel"`;
/// `zoom`, `"xy"`...): the same names as on Windows. False for a name it does not know.
pub fn set(h: HWND, name: &str, value: &str) -> bool {
    let mut known = false;
    change(h, |c| known = c.set(name, value));
    if known && matches!(name, "chart_type" | "data") {
        grow_again(h);
    }
    known
}

/// Series `k`'s own setting (`color`, `width`, `dash`, `marker`, `axis`...). False for a name it
/// does not know.
pub fn set_series(h: HWND, k: usize, name: &str, value: &str) -> bool {
    let mut known = false;
    change(h, |c| known = c.set_series(k, name, value));
    known
}

/// What it draws - see [`Type::from_name`] for the names.
pub fn set_type(h: HWND, kind: &str) {
    set(h, "chart_type", kind);
}

/// The words over it; empty for none.
pub fn set_title(h: HWND, title: &str) {
    set(h, "text", title);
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
        c.reset_zoom();
    });
    grow_again(h);
}

/// Its table as text (as [`set_data_text`]) with its headings `heads` in place of the text's first
/// line: Studio's code gives them translated, one name at a time (each heading through the program's `t`).
pub fn set_data_heads(h: HWND, heads: &[&str], text: &str) {
    set_data_text(h, &Data::with_heads(text, heads));
}

/// A compass's shaded bearings, as words: `120-200` (more after commas; a range may cross north,
/// `350-10`); empty for none.
pub fn set_sectors(h: HWND, bearings: &str) {
    set(h, "sectors", bearings);
}

/// A wind rose's speed bands' upper edges, as words: `5, 10, 20` (the last band above 20); empty:
/// those.
pub fn set_bins(h: HWND, edges: &str) {
    set(h, "speed_bins", edges);
}

/// A wind rose's calm speed (below it, calm): `1`; empty: 1, `0`: never calm.
pub fn set_calm(h: HWND, speed: &str) {
    set(h, "calm", speed);
}

/// How a helideck's H is turned on a wind sock chart, degrees clockwise.
pub fn set_heading(h: HWND, degrees: &str) {
    set(h, "heading", degrees);
}

/// A wind rose's sectors: 16 or 36 (4 to 72).
pub fn set_directions(h: HWND, n: &str) {
    set(h, "directions", n);
}

/// The value axis' lowest (`YMin`, once `ValueMin`), as words: `0`; empty: from the values.
pub fn set_value_min(h: HWND, v: &str) {
    set(h, "y_min", v);
}

/// The value axis' highest (`YMax`), as words: `360`; empty: from the values.
pub fn set_value_max(h: HWND, v: &str) {
    set(h, "y_max", v);
}

/// The value axis' step between its lines (`YStep`), as words: `90`; empty: as many as fit.
pub fn set_value_step(h: HWND, v: &str) {
    set(h, "y_step", v);
}

/// Values that go round (`Wrap`), as words: `360` for directions - a line crossing north goes off
/// one edge and on at the other; empty: none.
pub fn set_wrap(h: HWND, v: &str) {
    set(h, "wrap", v);
}

/// Each point of a line marked, each series its own shape (`Markers`).
pub fn set_markers(h: HWND, on: bool) {
    change(h, |c| c.markers = on);
}

/// Where the legend is (`LegendDocking`): `top`, `right` or `bottom`.
pub fn set_legend_docking(h: HWND, at: &str) {
    set(h, "legend_docking", at);
}

/// Zoomed into categories `from` to `to` (their places from 0; a scatter chart's X values).
pub fn zoom_to(h: HWND, from: f64, to: f64) {
    change(h, |c| c.zoom_to(from, to));
}

/// The whole shown again.
pub fn reset_zoom(h: HWND) {
    change(h, |c| c.reset_zoom());
}

/// Whether a part is zoomed into.
pub fn zoomed(h: HWND) -> bool {
    read(h, |c| c.zoomed()).unwrap_or(false)
}

/// Whether series `k` is shown: a click on its name in the legend hides it.
pub fn series_shown(h: HWND, k: usize) -> bool {
    read(h, |c| !c.off.get(k).copied().unwrap_or(false) && !c.styles.get(k).is_some_and(|s| s.hidden)).unwrap_or(false)
}

/// Category `index`'s value in series `series` (both from 0): NaN where there is none.
pub fn value(h: HWND, index: usize, series: usize) -> f64 {
    read(h, |c| c.data.value(index, series)).unwrap_or(f64::NAN)
}

/// Category `index`'s name - its time, its month.
pub fn label(h: HWND, index: usize) -> String {
    read(h, |c| c.data.labels.get(index).cloned().unwrap_or_default()).unwrap_or_default()
}

/// Series `k`'s name, as in the table's first line.
pub fn series_name(h: HWND, k: usize) -> String {
    read(h, |c| c.data.series().get(k).cloned().unwrap_or_default()).unwrap_or_default()
}

/// Series `k` shown or hidden, as a click on its name in the legend does.
pub fn show_series(h: HWND, k: usize, on: bool) {
    change(h, |c| {
        if c.off.len() <= k {
            c.off.resize(k + 1, false);
        }
        c.off[k] = !on;
    });
}

/// Its table as CSV text: the headings, then each category and its values.
pub fn csv(h: HWND) -> String {
    read(h, |c| c.csv()).unwrap_or_default()
}

/// The chart's file name: `given` (a path's file name), else its title, else "chart".
fn file_name(h: HWND, given: &str, ext: &str) -> String {
    let given = given.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if !given.is_empty() {
        return given.to_string();
    }
    let name = read(h, |c| c.title.clone()).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "chart".into());
    let name: String = name.chars().map(|ch| if r#"\/:*?"<>|"#.contains(ch) { '_' } else { ch }).collect();
    format!("{name}.{ext}")
}

/// A file the browser downloads: `url` (a data: address) saved as `name`.
fn download(url: &str, name: &str) {
    let a = win::make("a");
    let _ = a.set_attribute("href", url);
    let _ = a.set_attribute("download", name);
    let _ = a.style().set_property("display", "none");
    if let Some(body) = win::document().body() {
        let _ = body.append_child(&a);
        a.click();
        let _ = body.remove_child(&a);
    }
}

fn data_url(mime: &str, text: &str) -> String {
    format!("data:{mime};charset=utf-8,{}", String::from(js_sys::encode_uri_component(text)))
}

/// The chart's canvas as the page shows it, drawn with nothing the mouse is doing.
fn still_canvas(h: HWND) -> Option<web_sys::HtmlCanvasElement> {
    // and grown: a picture is the whole chart, never a moment of its growing in
    let keep = CHARTS.with(|c| c.borrow_mut().get_mut(&h.0).map(|c| (c.hot.take(), c.pointer.take(), c.drag.take())));
    let grows = SHOWN.with(|s| s.borrow_mut().get_mut(&h.0).and_then(Option::take));
    paint::paint_now(h);
    if let Some(k) = keep {
        CHARTS.with(|c| {
            if let Some(c) = c.borrow_mut().get_mut(&h.0) {
                (c.hot, c.pointer, c.drag) = k;
            }
        });
    }
    if grows.is_some() {
        SHOWN.with(|s| s.borrow_mut().insert(h.0, grows));
    }
    let e = el(h)?;
    let c = e.query_selector(":scope > canvas.phai-paint").ok().flatten()?;
    Some(c.unchecked_into())
}

/// The chart downloaded as a PNG picture named `name` (empty: its title), as sharp as the screen shows it.
pub fn export_png(h: HWND, name: &str) {
    if let Some(url) = still_canvas(h).and_then(|c| c.to_data_url().ok()) {
        download(&url, &file_name(h, name, "png"));
    }
    paint::invalidate(h);
}

/// The chart as an SVG picture: the same drawing as shapes and words.
pub fn svg(h: HWND) -> String {
    let Some(e) = el(h) else { return String::new() };
    let (w, hh) = (e.client_width().max(1) as f32, e.client_height().max(1) as f32);
    let lk = look(h);
    let font = win::window().get_computed_style(&e).ok().flatten().map(|s| {
        let g = |p: &str| s.get_property_value(p).unwrap_or_default();
        (format!("{} {} {}", g("font-weight"), g("font-size"), g("font-family")), g("font-family"))
    });
    let (font, family) = font.unwrap_or_else(|| ("400 13px sans-serif".into(), "sans-serif".into()));
    // the words measured on a canvas of their own, with the page's fonts
    let probe: web_sys::HtmlCanvasElement = win::make("canvas").unchecked_into();
    let Some(cx) = probe.get_context("2d").ok().flatten().and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) else { return String::new() };
    let mut m = Canvas { cx: &cx, font, clipped: false };
    let line_h = m.text_height();
    CHARTS.with(|c| {
        let mut all = c.borrow_mut();
        let Some(c) = all.get_mut(&h.0) else { return String::new() };
        let grow = std::mem::replace(&mut c.grow, 1.0);
        let out = c.svg(w, hh, 1.0, &lk, &|w| crate::text::lines(w), line_h, &family, |s, b| m.text_width(s, b));
        c.grow = grow;
        out
    })
}

/// The chart downloaded as an SVG picture.
pub fn export_svg(h: HWND, name: &str) {
    let s = svg(h);
    if !s.is_empty() {
        download(&data_url("image/svg+xml", &s), &file_name(h, name, "svg"));
    }
}

/// Its table downloaded as a CSV file (marked UTF-8, so Excel reads Thai right).
pub fn export_csv(h: HWND, name: &str) {
    download(&data_url("text/csv", &format!("\u{feff}{}", csv(h))), &file_name(h, name, "csv"));
}

/// The chart's picture on the clipboard (where the browser allows it: a page over https).
pub fn copy(h: HWND) {
    let Some(c) = still_canvas(h) else { return };
    paint::invalidate(h);
    let done = Closure::once_into_js(move |blob: JsValue| {
        if blob.is_null() || blob.is_undefined() {
            return;
        }
        let rec = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&rec, &JsValue::from_str("image/png"), &blob);
        if let Ok(item) = web_sys::ClipboardItem::new_with_record_from_str_to_blob_promise(&rec) {
            let _ = win::window().navigator().clipboard().write(&js_sys::Array::of1(&item));
        }
    });
    let _ = c.to_blob(done.unchecked_ref());
}

/// Its table on the clipboard as text, tabs between the cells (to paste into a spreadsheet).
pub fn copy_data(h: HWND) {
    let d = Data::parse(&csv(h));
    let mut out = d.headers.join("\t");
    for (i, l) in d.labels.iter().enumerate() {
        out.push('\n');
        out.push_str(l);
        for v in &d.values[i] {
            out.push('\t');
            if v.is_finite() {
                out.push_str(&v.to_string());
            }
        }
    }
    let _ = win::window().navigator().clipboard().write_text(&out);
}

/// The chart printed: its picture alone in a window of its own, the browser's print dialog over it.
pub fn print(h: HWND) {
    let Some(url) = still_canvas(h).and_then(|c| c.to_data_url().ok()) else { return };
    paint::invalidate(h);
    let title = read(h, |c| c.title.clone()).unwrap_or_default();
    let Ok(Some(w)) = win::window().open_with_url("") else { return };
    if let Some(doc) = w.document() {
        doc.set_title(&title);
        if let Some(body) = doc.body() {
            body.set_inner_html(&format!("<img src=\"{url}\" style=\"max-width:100%\" onload=\"window.print()\">"));
        }
    }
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
    let mut lk = phai_chart::Look::from_theme(back, text, var("--muted"), var("--border"), var("--accent"), dark);
    // its CSS padding is room inside the drawing (the canvas fills the box, padding and all); its
    // border and round corners the browser draws itself
    let pad = own.as_ref().and_then(|s| s.get_property_value("padding-top").ok()).and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok());
    lk.pad = pad.filter(|p| *p > 0.0).map(|p| p.min(400.0));
    lk
}

fn draw(h: HWND, e: &PaintEventArgs) {
    growing(h);
    let lk = look(h);
    let mut s = Canvas { cx: e.context(), font: e.font().to_string(), clipped: false };
    let all = Rect::new(0.0, 0.0, e.width as f32, e.height as f32);
    CHARTS.with(|c| {
        if let Some(c) = c.borrow_mut().get_mut(&h.0) {
            c.draw(&mut s, all, 1.0, &lk, &|w| crate::text::lines(w));
        }
    });
    s.clip(None);
}

/// A chart's surface in the browser: a canvas' 2D context, in the control's own pixels.
struct Canvas<'a> {
    cx: &'a CanvasRenderingContext2d,
    font: String,
    /// A clip is on (the context saved before it).
    clipped: bool,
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

    fn text_turned(&mut self, s: &str, x: f32, y: f32, degrees: f32, c: Rgba, bold: bool) {
        if s.is_empty() {
            return;
        }
        self.set_font(bold);
        let cx = self.cx;
        cx.save();
        let _ = cx.translate(x as f64, y as f64);
        let _ = cx.rotate((degrees as f64).to_radians());
        // across the axis: centred on the point; along it at a slant: ending there
        if degrees.abs() > 89.0 {
            cx.set_text_align("center");
            cx.set_text_baseline("top");
        } else {
            cx.set_text_align("right");
            cx.set_text_baseline("top");
        }
        cx.set_fill_style_str(&c.css());
        let _ = cx.fill_text(s, 0.0, 0.0);
        cx.restore();
    }

    fn clip(&mut self, r: Option<Rect>) {
        if self.clipped {
            self.cx.restore();
            self.clipped = false;
        }
        if let Some(r) = r {
            self.cx.save();
            self.cx.begin_path();
            self.cx.rect(r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64);
            self.cx.clip();
            self.clipped = true;
        }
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
