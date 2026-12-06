//! Phai's charts, drawn the same way wherever they show: columns, bars, lines, areas, a pie, a
//! doughnut or candlesticks. Its data is a table: the first row names the columns - what the
//! categories are, then each series - and each row after it is a category and its values
//! (`Month, Sales, Cost` / `Jan, 120, 80`). Candlesticks take `Day, Open, High, Low, Close`.
//!
//! [`Chart::draw`] lays a chart out and draws it on a [`Surface`]: phai-ui's is GDI+ on a window,
//! phai-web's a `<canvas>` - so a chart on a form looks the same on Windows and in a browser.
//! [`Chart::hit`] says what is under the mouse, from where the last drawing put things.

mod dial;
pub use dial::{parse_bins, parse_sectors, Rose};

/// A colour with how opaque it is (255: solid).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
        Rgba { r, g, b, a: 255 }
    }

    /// The same colour, `a` opaque.
    pub const fn alpha(self, a: u8) -> Rgba {
        Rgba { a, ..self }
    }

    /// Part way from `self` to `to`.
    pub fn mix(self, to: Rgba, t: f32) -> Rgba {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8;
        Rgba { r: m(self.r, to.r), g: m(self.g, to.g), b: m(self.b, to.b), a: m(self.a, to.a) }
    }

    /// As CSS writes it: `rgba(18,133,95,1)`.
    pub fn css(self) -> String {
        format!("rgba({},{},{},{:.3})", self.r, self.g, self.b, self.a as f32 / 255.0)
    }
}

/// What the chart draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Type {
    /// Upright bars, each series side by side.
    #[default]
    Column,
    /// Bars lying across.
    Bar,
    Line,
    /// A line with the room under it filled.
    Area,
    /// The first series' values as slices of a circle.
    Pie,
    /// A pie with a hole, its total in the middle.
    Doughnut,
    /// Open, high, low and close for each category - a market's days.
    Candlestick,
    /// A dial 0-360 with a needle for each series, from the last row ([`dial`]).
    Compass,
    /// The time the wind blew from each direction, stacked by speed ([`dial`]).
    Windrose,
    /// A helideck seen from above with its wind sock blowing as the last row says ([`dial`]).
    Windsock,
}

impl Type {
    /// By its `.phf` name: `column`, `bar`, `line`, `area`, `pie`, `doughnut`, `candlestick`.
    pub fn from_name(s: &str) -> Type {
        match s.trim().to_ascii_lowercase().as_str() {
            "bar" => Type::Bar,
            "line" => Type::Line,
            "area" => Type::Area,
            "pie" => Type::Pie,
            "doughnut" | "donut" => Type::Doughnut,
            "candlestick" | "candle" | "stock" => Type::Candlestick,
            "compass" | "dial" => Type::Compass,
            "windrose" | "wind_rose" | "rose" => Type::Windrose,
            "windsock" | "wind_sock" | "helideck" => Type::Windsock,
            _ => Type::Column,
        }
    }

    /// A pie or a doughnut.
    pub fn round(self) -> bool {
        matches!(self, Type::Pie | Type::Doughnut)
    }
}

/// The chart's table: the columns' names, then a category and its values for each row.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Data {
    /// What the categories are (`Month`), then each series' name.
    pub headers: Vec<String>,
    pub labels: Vec<String>,
    /// For each category, its value in each series (NaN where a cell is empty or not a number).
    pub values: Vec<Vec<f64>>,
}

impl Data {
    /// From lines of text, a comma (or a tab) between cells, the first line the headings. Numbers
    /// may have thousands commas inside quotes: `"1,200"`.
    pub fn parse(text: &str) -> Data {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let mut d = Data::default();
        let Some(head) = lines.next() else { return d };
        d.headers = cells(head);
        for l in lines {
            let mut c = cells(l);
            if c.is_empty() {
                continue;
            }
            let label = c.remove(0);
            d.labels.push(label);
            d.values.push(c.iter().map(|v| number(v)).collect());
        }
        d
    }

    /// Rows of cells as the text [`Data::parse`] reads: a cell with a comma in quotes.
    pub fn text_of(rows: &[Vec<String>]) -> String {
        let lines: Vec<String> = rows.iter().map(|r| r.iter().map(|c| if c.contains(',') { format!("\"{c}\"") } else { c.clone() }).collect::<Vec<_>>().join(",")).collect();
        lines.join("\n")
    }

    /// The table's text with its first line (the headings) put as `heads`, each cell quoted when it
    /// has a comma: the headings in the program's language, the values as they were (a client project's
    /// request: a chart's series named in Thai).
    pub fn with_heads(text: &str, heads: &[&str]) -> String {
        let head = heads.iter().map(|c| if c.contains(',') || c.contains('"') { format!("\"{}\"", c.replace('"', "")) } else { c.to_string() }).collect::<Vec<_>>().join(",");
        let mut lines = text.lines().skip_while(|l| l.trim().is_empty());
        let _ = lines.next();
        std::iter::once(head).chain(lines.map(str::to_string)).collect::<Vec<_>>().join("\n")
    }

    /// The series' names: the headings after the first, or "Series 1"... where there are none.
    pub fn series(&self) -> Vec<String> {
        let n = self.values.iter().map(Vec::len).max().unwrap_or(0).max(self.headers.len().saturating_sub(1));
        (0..n).map(|i| self.headers.get(i + 1).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| format!("Series {}", i + 1))).collect()
    }

    /// Category `row`'s value in series `series`; NaN where there is none.
    pub fn value(&self, row: usize, series: usize) -> f64 {
        self.values.get(row).and_then(|r| r.get(series)).copied().unwrap_or(f64::NAN)
    }
}

/// A line's cells: split at commas or tabs, outside double quotes, trimmed.
fn cells(line: &str) -> Vec<String> {
    let tab = line.contains('\t');
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => quoted = !quoted,
            '\t' if tab && !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            ',' if !tab && !quoted => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(ch),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn number(s: &str) -> f64 {
    s.trim().replace([',', '฿', '$', '%', ' '], "").parse::<f64>().unwrap_or(f64::NAN)
}

/// A round step for an axis of `range` cut in about `parts`: 1, 2, 2.5 or 5 times a power of ten.
pub fn nice_step(range: f64, parts: f64) -> f64 {
    if range.is_nan() || range <= 0.0 || !range.is_finite() {
        return 1.0;
    }
    let raw = range / parts.max(1.0);
    let p = 10f64.powf(raw.log10().floor());
    let f = raw / p;
    let m = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 2.5 {
        2.5
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    m * p
}

/// A number as an axis or a tip shows it: thousands grouped, the decimals the step needs.
pub fn show_number(v: f64, step: f64) -> String {
    // As many decimals as the step has: 2.5 one, 0.25 two, 250 none.
    let decimals = if step == 0.0 {
        if v.fract().abs() > 1e-9 { 2 } else { 0 }
    } else {
        (0..6)
            .find(|d| {
                let m = step * 10f64.powi(*d as i32);
                (m - m.round()).abs() < 1e-6 * m.abs().max(1.0)
            })
            .unwrap_or(6)
    };
    let s = format!("{:.*}", decimals, v.abs());
    let (int, frac) = match s.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (s.clone(), None),
    };
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out = format!("{out}.{f}");
    }
    if v < 0.0 && out.chars().any(|c| c.is_ascii_digit() && c != '0') {
        out.insert(0, '-');
    }
    out
}

fn number_or_dash(v: f64, step: f64) -> String {
    if v.is_finite() {
        show_number(v, if v.fract().abs() > 1e-9 { step.min(0.01) } else { step.max(1.0) })
    } else {
        "-".into()
    }
}

/// The series' colours: the theme's accent first, then colours apart from it and each other.
pub fn palette(accent: Option<Rgba>) -> Vec<Rgba> {
    let mut out = vec![accent.unwrap_or(Rgba::rgb(0x12, 0x85, 0x5f))];
    for c in [(0x3b, 0x82, 0xf6), (0xf5, 0x9e, 0x0b), (0xef, 0x44, 0x44), (0x8b, 0x5c, 0xf6), (0x06, 0xb6, 0xd4), (0xec, 0x48, 0x99), (0x84, 0xcc, 0x16), (0x64, 0x74, 0x8b)] {
        out.push(Rgba::rgb(c.0, c.1, c.2));
    }
    out
}

/// A candle that closed higher than it opened.
pub const UP: Rgba = Rgba::rgb(0x16, 0xa3, 0x4a);
/// One that closed lower.
pub const DOWN: Rgba = Rgba::rgb(0xdc, 0x26, 0x26);

/// The colours it is drawn in: what is behind it, the words, quiet words, lines, the series'.
#[derive(Clone, Debug)]
pub struct Look {
    pub back: Rgba,
    pub text: Rgba,
    pub muted: Rgba,
    pub grid: Rgba,
    pub axis: Rgba,
    /// The box with the values under the mouse.
    pub card: Rgba,
    pub palette: Vec<Rgba>,
}

impl Look {
    /// From a theme's colours: its background and words, and (when it has them) its `--muted`,
    /// `--border` and `--accent`; `dark` gives the values' box a lighter card.
    pub fn from_theme(back: Rgba, text: Rgba, muted: Option<Rgba>, border: Option<Rgba>, accent: Option<Rgba>, dark: bool) -> Look {
        let line = border.unwrap_or(text.mix(back, 0.8));
        Look {
            back,
            text,
            muted: muted.unwrap_or(text.mix(back, 0.45)),
            grid: line.mix(back, 0.45),
            axis: line,
            card: if dark { back.mix(Rgba::rgb(255, 255, 255), 0.08) } else { Rgba::rgb(255, 255, 255) },
            palette: palette(accent),
        }
    }
}

/// A rectangle in the surface's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
        Rect { left, top, right, bottom }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Across {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Down {
    Top,
    Middle,
    Bottom,
}

/// What a chart is drawn on. Shapes are smooth (anti-aliased); words are one line, cut with an
/// ellipsis when they do not fit their rectangle.
pub trait Surface {
    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba);
    /// A rectangle with its corners rounded by `r` - only the top ones when `top_only`.
    #[allow(clippy::too_many_arguments)]
    fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgba, top_only: bool);
    /// A line through `pts`, `width` wide, its joins round.
    fn line(&mut self, pts: &[(f32, f32)], c: Rgba, width: f32);
    /// The room between `pts` and the line across at `base` filled: `c` at the top of the chart
    /// (`top`), fading to `c` `faint` opaque at the base.
    fn area(&mut self, pts: &[(f32, f32)], base: f32, top: f32, c: Rgba, faint: u8);
    /// A filled circle.
    fn dot(&mut self, x: f32, y: f32, r: f32, c: Rgba);
    /// A slice of the circle in square `x, y, d, d`: from `start` degrees (0 at the right, going
    /// round the way a clock does) for `sweep`; its edge `edge_w` wide in `edge`.
    #[allow(clippy::too_many_arguments)]
    fn pie(&mut self, x: f32, y: f32, d: f32, start: f32, sweep: f32, c: Rgba, edge: Rgba, edge_w: f32);
    /// Words in `r` - bold or not - placed as `across` and `down` say.
    fn text(&mut self, s: &str, r: Rect, c: Rgba, bold: bool, across: Across, down: Down);
    fn text_width(&mut self, s: &str, bold: bool) -> f32;
    /// A line of words' height.
    fn text_height(&mut self) -> f32;
    /// A shape closed by `pts`, filled. A surface without it draws its outline.
    fn polygon(&mut self, pts: &[(f32, f32)], c: Rgba) {
        if pts.len() > 1 {
            let mut v = pts.to_vec();
            v.push(pts[0]);
            self.line(&v, c, 1.0);
        }
    }
    /// Words `size` pixels high in the middle of `r` (a dial's bearing in big digits). A surface
    /// with one size of words writes them as [`Surface::text`] does.
    fn big_text(&mut self, s: &str, r: Rect, c: Rgba, bold: bool, size: f32) {
        let _ = size;
        self.text(s, r, c, bold, Across::Center, Down::Middle);
    }
}

/// A chart: what it shows and how, and where its last drawing put things (for the mouse).
#[derive(Clone, Debug, Default)]
pub struct Chart {
    pub kind: Type,
    pub title: String,
    pub data: Data,
    pub legend: bool,
    /// How many categories [`Chart::add_point`] keeps; 0 all.
    pub max_points: usize,
    /// The category (or slice) under the mouse, shown with its values.
    pub hot: Option<usize>,
    /// A compass's shaded bearings, (from, to) clockwise: where no helicopter may land.
    pub sectors: Vec<(f64, f64)>,
    /// A wind rose's speed bands' upper edges; none: 5, 10, 20.
    pub bins: Vec<f64>,
    /// A wind rose's calm speed (below it, calm); none: 1.
    pub calm: Option<f64>,
    /// A wind rose's sectors; 0: 16.
    pub directions: usize,
    /// How a helideck's H is turned, degrees clockwise (the platform's heading).
    pub heading: f64,
    xs: Vec<f32>,
    plot: Rect,
    slices: Vec<(f32, f32)>,
    center: (f32, f32, f32),
}

impl Chart {
    /// An empty chart of columns with its legend.
    pub fn new() -> Chart {
        Chart { legend: true, ..Default::default() }
    }

    /// One more category at the end with its values, the first dropped past `max_points`.
    pub fn add_point(&mut self, label: &str, values: &[f64]) {
        self.data.labels.push(label.to_string());
        self.data.values.push(values.to_vec());
        if self.max_points > 0 {
            let over = self.data.labels.len().saturating_sub(self.max_points);
            self.data.labels.drain(..over);
            self.data.values.drain(..over);
        }
    }

    /// Every category taken out; the headings stay.
    pub fn clear(&mut self) {
        self.data.labels.clear();
        self.data.values.clear();
        self.hot = None;
    }

    /// The category, or the slice, at a point - as the last drawing put them.
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        if self.kind.round() {
            let (cx, cy, rad) = self.center;
            let (dx, dy) = (x - cx, y - cy);
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > rad || (self.kind == Type::Doughnut && dist < rad * 0.58) {
                return None;
            }
            let mut a = dy.atan2(dx).to_degrees();
            while a < -90.0 {
                a += 360.0;
            }
            return self.slices.iter().position(|(s, w)| a >= *s && a < s + w);
        }
        if self.xs.is_empty() {
            return None;
        }
        let p = self.plot;
        if x < p.left || x > p.right || y < p.top || y > p.bottom {
            return None;
        }
        let along = if self.kind == Type::Bar { y } else { x };
        self.xs.iter().enumerate().min_by(|a, b| (a.1 - along).abs().total_cmp(&(b.1 - along).abs())).map(|(i, _)| i)
    }

    /// The chart drawn in `r` of `s`: `scale` the pixels a design pixel is (1 at 96 DPI), `words`
    /// the program's words for "No data yet", "Up", "Down", "Total", "Open"...
    pub fn draw(&mut self, s: &mut dyn Surface, r: Rect, scale: f32, lk: &Look, words: &dyn Fn(&str) -> String) {
        let px = |v: i32| (v as f32 * scale).round();
        s.fill_rect(r.left, r.top, r.right - r.left, r.bottom - r.top, lk.back);
        let pad = px(12);
        let mut top = r.top + pad;
        if !self.title.is_empty() {
            s.text(&self.title, Rect::new(r.left + pad, top, r.right - pad, top + px(24)), lk.text, true, Across::Left, Down::Middle);
            top += px(28);
        }
        let series = self.data.series();
        let n = self.data.labels.len();
        self.xs.clear();
        self.slices.clear();
        // a compass or a wind rose: its dial even with no data
        if self.kind == Type::Windsock {
            self.draw_windsock(s, r, top, scale, lk, words);
            return;
        }
        if self.kind == Type::Windrose {
            self.draw_windrose(s, r, top, scale, lk, &|i| lk.palette[i % lk.palette.len()], words);
            return;
        }
        if self.kind == Type::Compass {
            let pal = lk.palette.clone();
            let colour = move |i: usize| pal[i % pal.len()];
            if self.legend && series.len() > 1 {
                let names: Vec<(String, Rgba)> = series.iter().enumerate().map(|(i, s)| (s.clone(), colour(i))).collect();
                top = self.legend_row(s, r, top, scale, lk, &names);
            }
            self.draw_compass(s, r, top, scale, lk, &colour, words);
            return;
        }
        if n == 0 || series.is_empty() {
            s.text(&words("No data yet"), Rect::new(r.left, top, r.right, r.bottom), lk.muted, false, Across::Center, Down::Middle);
            return;
        }
        let pal = lk.palette.clone();
        let colour = move |i: usize| pal[i % pal.len()];
        if self.kind.round() {
            self.draw_round(s, r, top, scale, lk, &colour, words);
            return;
        }
        if self.legend && (series.len() > 1 || self.kind == Type::Candlestick) {
            let names: Vec<(String, Rgba)> = if self.kind == Type::Candlestick { vec![(words("Up"), UP), (words("Down"), DOWN)] } else { series.iter().enumerate().map(|(i, s)| (s.clone(), colour(i))).collect() };
            let mut x = r.left + pad;
            let sw = px(10);
            for (name, col) in names {
                let w = s.text_width(&name, false);
                if x + sw + px(6) + w > r.right - pad {
                    break;
                }
                let cy = top + px(9);
                s.round_rect(x, cy - (sw / 2.0).floor(), sw, sw, px(3), col, false);
                s.text(&name, Rect::new(x + sw + px(6), top, x + sw + px(6) + w + 2.0, top + px(18)), lk.muted, false, Across::Left, Down::Middle);
                x += sw + px(6) + w + px(18);
            }
            top += px(26);
        }
        // The values' range, and the axis' round steps.
        let ser: Vec<usize> = if self.kind == Type::Candlestick { vec![0, 1, 2, 3] } else { (0..series.len()).collect() };
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for row in 0..n {
            for &k in &ser {
                let v = self.data.value(row, k);
                if v.is_finite() {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if !lo.is_finite() {
            lo = 0.0;
            hi = 1.0;
        }
        // Bars and areas stand on zero; lines and candles fit their values.
        if matches!(self.kind, Type::Column | Type::Bar | Type::Area) {
            lo = lo.min(0.0);
            hi = hi.max(0.0);
        }
        if hi - lo < 1e-12 {
            hi += 1.0;
            lo -= if lo == 0.0 { 0.0 } else { 1.0 };
        }
        // As many steps as there is room for: about one a 30 pixels up the chart (across, for bars).
        let label_h = px(20);
        let room = if self.kind == Type::Bar { ((r.right - r.left - 2.0 * pad) * 2.0 / 3.0 / px(90)) as i32 } else { ((r.bottom - pad - label_h - top - px(6)) / px(30)) as i32 };
        let step = nice_step(hi - lo, room.clamp(2, 6) as f64);
        let lo = (lo / step).floor() * step;
        let hi = (hi / step).ceil() * step;
        let ticks: Vec<f64> = (0..=(((hi - lo) / step).round() as usize).min(50)).map(|i| lo + i as f64 * step).collect();
        if self.kind == Type::Bar {
            self.draw_bars(s, r, top, scale, lk, &colour, &series, (lo, hi, step), &ticks);
            return;
        }
        let tick_w = ticks.iter().map(|t| s.text_width(&show_number(*t, step), false)).fold(0.0f32, f32::max);
        let plot = Rect::new(r.left + pad + tick_w + px(8), top + px(6), r.right - pad, r.bottom - pad - label_h);
        if plot.right - plot.left < px(20) || plot.bottom - plot.top < px(20) {
            return;
        }
        self.plot = plot;
        let y_of = |v: f64| plot.bottom - ((v - lo) / (hi - lo)) as f32 * (plot.bottom - plot.top);
        // The lines across at each step, and their numbers.
        for t in &ticks {
            let y = y_of(*t).round();
            s.fill_rect(plot.left, y, plot.right - plot.left, 1.0, if t.abs() < step * 1e-9 { lk.axis } else { lk.grid });
            s.text(&show_number(*t, step), Rect::new(r.left + pad, y - px(9), plot.left - px(8), y + px(9)), lk.muted, false, Across::Right, Down::Middle);
        }
        s.fill_rect(plot.left, plot.bottom, plot.right - plot.left, 1.0, lk.axis);
        let slot = (plot.right - plot.left) / n as f32;
        let x_mid = |i: usize| plot.left + slot * (i as f32 + 0.5);
        self.xs = (0..n).map(|i| x_mid(i).round()).collect();
        // The categories' names under it - as many as fit.
        let widest = self.data.labels.iter().map(|l| s.text_width(l, false)).fold(0.0f32, f32::max) + px(10);
        let every = ((widest / slot).ceil() as usize).max(1);
        for i in (0..n).step_by(every) {
            let x = x_mid(i).round();
            let half = (widest / 2.0).floor();
            s.text(&self.data.labels[i], Rect::new(x - half - px(20), plot.bottom + px(4), x + half + px(20), plot.bottom + label_h), lk.muted, false, Across::Center, Down::Top);
        }
        // The one under the mouse, behind the data.
        let hot = self.hot.filter(|k| *k < n);
        if let Some(k) = hot {
            let x = x_mid(k);
            if matches!(self.kind, Type::Column | Type::Candlestick) {
                s.fill_rect(x - slot / 2.0, plot.top, slot, plot.bottom - plot.top, lk.text.alpha(14));
            } else {
                s.fill_rect(x - 0.5, plot.top, 1.0, plot.bottom - plot.top, lk.muted.alpha(160));
            }
        }
        match self.kind {
            Type::Column => {
                let group = slot * if n > 60 { 0.9 } else { 0.72 };
                let s_n = series.len() as f32;
                let gap = if s_n > 1.0 { (group * 0.06).min(px(3)) } else { 0.0 };
                let w = ((group - gap * (s_n - 1.0)) / s_n).max(1.0);
                let zero = y_of(0.0f64.max(lo).min(hi));
                for i in 0..n {
                    let x0 = x_mid(i) - group / 2.0;
                    for k in 0..series.len() {
                        let v = self.data.value(i, k);
                        if !v.is_finite() {
                            continue;
                        }
                        let y = y_of(v);
                        let (top_y, height) = if y < zero { (y, zero - y) } else { (zero, y - zero) };
                        let alpha = if hot.is_some_and(|h| h != i) { 150 } else { 255 };
                        let x = x0 + k as f32 * (w + gap);
                        if v >= 0.0 {
                            s.round_rect(x, top_y, w, height.max(1.0), (w * 0.22).min(px(5)), colour(k).alpha(alpha), true);
                        } else {
                            s.fill_rect(x, top_y, w, height.max(1.0), colour(k).alpha(alpha));
                        }
                    }
                }
            }
            Type::Line | Type::Area => {
                for k in 0..series.len() {
                    let pts: Vec<(f32, f32)> = (0..n)
                        .filter_map(|i| {
                            let v = self.data.value(i, k);
                            v.is_finite().then(|| (x_mid(i), y_of(v)))
                        })
                        .collect();
                    if self.kind == Type::Area {
                        s.area(&pts, y_of(0.0f64.max(lo)), plot.top, colour(k).alpha(if series.len() > 1 { 70 } else { 110 }), 8);
                    }
                    s.line(&pts, colour(k), px(2).max(2.0) + 0.5);
                    if slot >= px(16) {
                        for p in &pts {
                            s.dot(p.0, p.1, px(4), lk.back);
                            s.dot(p.0, p.1, px(3) - 0.5, colour(k));
                        }
                    }
                }
                if let Some(h) = hot {
                    for k in 0..series.len() {
                        let v = self.data.value(h, k);
                        if v.is_finite() {
                            s.dot(x_mid(h), y_of(v), px(6), colour(k).alpha(60));
                            s.dot(x_mid(h), y_of(v), px(4), colour(k));
                        }
                    }
                }
            }
            Type::Candlestick => {
                let w = (slot * 0.62).max(1.0);
                for i in 0..n {
                    let (o, hgh, low, cl) = (self.data.value(i, 0), self.data.value(i, 1), self.data.value(i, 2), self.data.value(i, 3));
                    if ![o, hgh, low, cl].iter().all(|v| v.is_finite()) {
                        continue;
                    }
                    let col = if cl >= o { UP } else { DOWN };
                    let x = x_mid(i);
                    s.fill_rect(x - 0.6, y_of(hgh), 1.2f32.max(px(1)), (y_of(low) - y_of(hgh)).max(1.0), col);
                    let (a, b) = (y_of(o.max(cl)), y_of(o.min(cl)));
                    s.round_rect(x - w / 2.0, a, w, (b - a).max(1.5), (w * 0.15).min(px(2)), col, false);
                }
            }
            _ => {}
        }
        if let Some(k) = hot {
            let rows: Vec<(String, String, Rgba)> = if self.kind == Type::Candlestick {
                let names = ["Open", "High", "Low", "Close"];
                let col = if self.data.value(k, 3) >= self.data.value(k, 0) { UP } else { DOWN };
                (0..4).map(|i| (self.data.headers.get(i + 1).cloned().unwrap_or_else(|| words(names[i])), show_number(self.data.value(k, i), step.min(1.0) / 10.0), col)).collect()
            } else {
                series.iter().enumerate().map(|(i, name)| (name.clone(), number_or_dash(self.data.value(k, i), step), colour(i))).collect()
            };
            let heading = self.data.labels[k].clone();
            tip(s, r, scale, lk, x_mid(k).trunc(), plot, &heading, &rows);
        }
    }

    /// Bars lying across: the categories down the left, the values along the bottom.
    #[allow(clippy::too_many_arguments)]
    fn draw_bars(&mut self, s: &mut dyn Surface, r: Rect, top: f32, scale: f32, lk: &Look, colour: &dyn Fn(usize) -> Rgba, series: &[String], (lo, hi, step): (f64, f64, f64), ticks: &[f64]) {
        let px = |v: i32| (v as f32 * scale).round();
        let pad = px(12);
        let n = self.data.labels.len();
        let names_w = self.data.labels.iter().map(|l| s.text_width(l, false)).fold(0.0f32, f32::max).min((r.right - r.left) / 3.0);
        let plot = Rect::new(r.left + pad + names_w + px(10), top + px(4), r.right - pad - px(10), r.bottom - pad - px(20));
        if plot.right - plot.left < px(20) || plot.bottom - plot.top < px(10) {
            return;
        }
        self.plot = plot;
        let x_of = |v: f64| plot.left + ((v - lo) / (hi - lo)) as f32 * (plot.right - plot.left);
        for t in ticks {
            let x = x_of(*t).round();
            s.fill_rect(x, plot.top, 1.0, plot.bottom - plot.top, if t.abs() < step * 1e-9 { lk.axis } else { lk.grid });
            s.text(&show_number(*t, step), Rect::new(x - px(40), plot.bottom + px(4), x + px(40), plot.bottom + px(20)), lk.muted, false, Across::Center, Down::Top);
        }
        let slot = (plot.bottom - plot.top) / n as f32;
        let y_mid = |i: usize| plot.top + slot * (i as f32 + 0.5);
        self.xs = (0..n).map(|i| y_mid(i).round()).collect();
        let every = ((s.text_height() / slot).ceil() as usize).max(1);
        for i in (0..n).step_by(every) {
            let y = y_mid(i).round();
            s.text(&self.data.labels[i], Rect::new(r.left + pad, y - px(10), plot.left - px(10), y + px(10)), lk.muted, false, Across::Right, Down::Middle);
        }
        let hot = self.hot.filter(|k| *k < n);
        if let Some(k) = hot {
            s.fill_rect(plot.left, y_mid(k) - slot / 2.0, plot.right - plot.left, slot, lk.text.alpha(14));
        }
        let group = slot * 0.72;
        let hgt = (group / series.len() as f32).max(1.0);
        let zero = x_of(0.0f64.max(lo).min(hi));
        for i in 0..n {
            let y0 = y_mid(i) - group / 2.0;
            for k in 0..series.len() {
                let v = self.data.value(i, k);
                if !v.is_finite() {
                    continue;
                }
                let x = x_of(v);
                let (left, w) = if x < zero { (x, zero - x) } else { (zero, x - zero) };
                s.round_rect(left, y0 + k as f32 * hgt, w.max(1.0), (hgt - 1.0).max(1.0), (hgt * 0.25).min(px(4)), colour(k), false);
            }
        }
        if let Some(k) = hot {
            let rows: Vec<(String, String, Rgba)> = series.iter().enumerate().map(|(i, name)| (name.clone(), number_or_dash(self.data.value(k, i), step), colour(i))).collect();
            let heading = self.data.labels[k].clone();
            tip(s, r, scale, lk, ((plot.left + plot.right) / 2.0).round(), plot, &heading, &rows);
        }
    }

    /// A pie or a doughnut of the first series, its slices named on the right.
    #[allow(clippy::too_many_arguments)]
    fn draw_round(&mut self, s: &mut dyn Surface, r: Rect, top: f32, scale: f32, lk: &Look, colour: &dyn Fn(usize) -> Rgba, words: &dyn Fn(&str) -> String) {
        let px = |v: i32| (v as f32 * scale).round();
        let pad = px(12);
        let n = self.data.labels.len();
        let values: Vec<f64> = (0..n).map(|i| self.data.value(i, 0).max(0.0)).map(|v| if v.is_finite() { v } else { 0.0 }).collect();
        let total: f64 = values.iter().sum();
        let legend_w = if self.legend { (self.data.labels.iter().map(|l| s.text_width(l, false)).fold(0.0f32, f32::max) + px(90)).min((r.right - r.left) / 2.0).floor() } else { 0.0 };
        let avail_w = r.right - r.left - 2.0 * pad - legend_w;
        let avail_h = r.bottom - top - pad;
        let d = avail_w.min(avail_h).max(px(20));
        let cx = r.left + pad + avail_w / 2.0;
        let cy = top + avail_h / 2.0;
        self.center = (cx, cy, d / 2.0);
        let mut start = -90.0f32;
        for (i, v) in values.iter().enumerate() {
            let sweep = if total > 0.0 { (*v / total * 360.0) as f32 } else { 0.0 };
            self.slices.push((start, sweep));
            if sweep > 0.0 {
                let grow = if self.hot == Some(i) { px(5) } else { 0.0 };
                let mid = (start + sweep / 2.0).to_radians();
                let (dx, dy) = (mid.cos() * grow, mid.sin() * grow);
                s.pie(cx - d / 2.0 + dx, cy - d / 2.0 + dy, d, start, sweep, colour(i), lk.back, if n > 1 { px(2) } else { 0.0 });
            }
            start += sweep;
        }
        if self.kind == Type::Doughnut {
            s.dot(cx, cy, d * 0.58 / 2.0, lk.back);
            let (heading, value) = match self.hot.filter(|k| *k < n) {
                Some(k) => (self.data.labels[k].clone(), show_number(values[k], 1.0)),
                None => (words("Total"), show_number(total, 1.0)),
            };
            let t = |v: f32| v.trunc();
            s.text(&heading, Rect::new(t(cx - d * 0.28), t(cy - px(22)), t(cx + d * 0.28), t(cy)), lk.muted, false, Across::Center, Down::Bottom);
            s.text(&value, Rect::new(t(cx - d * 0.3), t(cy), t(cx + d * 0.3), t(cy + px(26))), lk.text, true, Across::Center, Down::Top);
        }
        if self.legend {
            let x = r.right - pad - legend_w + px(10);
            let row_h = px(22).min(((r.bottom - pad - top) / n.max(1) as f32).floor()).max(s.text_height());
            let y0 = (cy - row_h * n as f32 / 2.0).floor().max(top);
            for (i, label) in self.data.labels.iter().enumerate() {
                let y = y0 + row_h * i as f32;
                if y + row_h > r.bottom - pad {
                    break;
                }
                s.round_rect(x, (y + row_h / 2.0).floor() - px(5), px(10), px(10), px(3), colour(i), false);
                let pct = if total > 0.0 { values[i] / total * 100.0 } else { 0.0 };
                let nr = Rect::new(x + px(16), y, r.right - pad, y + row_h);
                s.text(label, nr, lk.text, self.hot == Some(i), Across::Left, Down::Middle);
                s.text(&format!("{pct:.0}%"), nr, lk.muted, false, Across::Right, Down::Middle);
            }
        }
    }
}

/// The box with the values under the mouse, beside the line at `x`, kept inside the chart.
#[allow(clippy::too_many_arguments)]
fn tip(s: &mut dyn Surface, all: Rect, scale: f32, lk: &Look, x: f32, plot: Rect, heading: &str, rows: &[(String, String, Rgba)]) {
    let px = |v: i32| (v as f32 * scale).round();
    let line_h = px(20);
    let names_w = rows.iter().map(|(n, _, _)| s.text_width(n, false)).fold(0.0f32, f32::max);
    let values_w = rows.iter().map(|(_, v, _)| s.text_width(v, true)).fold(0.0f32, f32::max);
    let w = (px(10) + px(14) + names_w + px(16) + values_w + px(10)).max(s.text_width(heading, true) + px(20));
    let ht = px(8) + line_h * (rows.len() as f32 + 1.0) + px(6);
    let mut left = x + px(12);
    if left + w > plot.right {
        left = x - px(12) - w;
    }
    let left = left.max(plot.left);
    // Inside the chart: from the top of the drawing, moved up when it would run off the bottom.
    let top = (plot.top + px(4)).min(all.bottom - ht - px(2)).max(all.top + px(2));
    s.round_rect(left + 1.0, top + 2.0, w, ht, px(6), Rgba::rgb(0, 0, 0).alpha(28), false);
    s.round_rect(left, top, w, ht, px(6), lk.axis, false);
    s.round_rect(left + 1.0, top + 1.0, w - 2.0, ht - 2.0, px(6) - 1.0, lk.card, false);
    s.text(heading, Rect::new(left + px(10), top + px(5), left + w - px(8), top + px(5) + line_h), lk.text, true, Across::Left, Down::Middle);
    for (i, (name, value, col)) in rows.iter().enumerate() {
        let y = top + px(5) + line_h * (i as f32 + 1.0);
        s.dot(left + px(14), y + (line_h / 2.0).floor(), px(4), *col);
        let nr = Rect::new(left + px(24), y, left + w - px(10), y + line_h);
        s.text(name, nr, lk.muted, false, Across::Left, Down::Middle);
        s.text(value, nr, lk.text, true, Across::Right, Down::Middle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_is_read_from_lines() {
        let d = Data::parse("Month, Sales, Cost\nJan, 120, 80\nFeb, \"1,200\", x\n\nMar, 90");
        assert_eq!(d.headers, ["Month", "Sales", "Cost"]);
        assert_eq!(d.labels, ["Jan", "Feb", "Mar"]);
        assert_eq!(d.values[1][0], 1200.0);
        assert!(d.values[1][1].is_nan(), "a cell that is not a number is a gap");
        assert_eq!(d.series(), ["Sales", "Cost"]);
        let t = Data::parse("วัน\tเปิด\tสูง\tต่ำ\tปิด\nจ.\t10\t12\t9\t11");
        assert_eq!(t.values[0], [10.0, 12.0, 9.0, 11.0]);
        let rows = vec![vec!["Month".to_string(), "Sales".into()], vec!["Jan".into(), "1,200".into()]];
        assert_eq!(Data::parse(&Data::text_of(&rows)).values[0][0], 1200.0);
    }

    #[test]
    fn axis_steps_are_round() {
        assert_eq!(nice_step(100.0, 5.0), 20.0);
        assert_eq!(nice_step(1200.0, 5.0), 250.0);
        assert_eq!(nice_step(7.0, 5.0), 2.0);
        assert_eq!(nice_step(0.9, 5.0), 0.2);
        assert_eq!(show_number(12500.0, 2500.0), "12,500");
        assert_eq!(show_number(0.4, 0.2), "0.4");
        assert_eq!(show_number(-1500.0, 500.0), "-1,500");
        assert_eq!(show_number(102.5, 2.5), "102.5");
        assert_eq!(show_number(0.25, 0.25), "0.25");
    }

    #[test]
    fn types_by_name() {
        assert_eq!(Type::from_name("Line"), Type::Line);
        assert_eq!(Type::from_name("donut"), Type::Doughnut);
        assert_eq!(Type::from_name("nonsense"), Type::Column);
    }

    #[test]
    fn points_past_the_most_drop_the_oldest() {
        let mut c = Chart::new();
        c.max_points = 2;
        for (i, l) in ["a", "b", "c"].iter().enumerate() {
            c.add_point(l, &[i as f64]);
        }
        assert_eq!(c.data.labels, ["b", "c"]);
        assert_eq!(c.data.values, [[1.0], [2.0]]);
    }

    /// A surface that only counts and measures: the layout and the mouse checked without a window.
    #[derive(Default)]
    struct Count {
        rects: usize,
        words: Vec<String>,
        pies: usize,
    }

    impl Surface for Count {
        fn fill_rect(&mut self, _: f32, _: f32, _: f32, _: f32, _: Rgba) {
            self.rects += 1;
        }
        fn round_rect(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: Rgba, _: bool) {
            self.rects += 1;
        }
        fn line(&mut self, _: &[(f32, f32)], _: Rgba, _: f32) {}
        fn area(&mut self, _: &[(f32, f32)], _: f32, _: f32, _: Rgba, _: u8) {}
        fn dot(&mut self, _: f32, _: f32, _: f32, _: Rgba) {}
        fn pie(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: Rgba, _: Rgba, _: f32) {
            self.pies += 1;
        }
        fn text(&mut self, s: &str, _: Rect, _: Rgba, _: bool, _: Across, _: Down) {
            self.words.push(s.to_string());
        }
        fn text_width(&mut self, s: &str, _: bool) -> f32 {
            s.chars().count() as f32 * 7.0
        }
        fn text_height(&mut self) -> f32 {
            16.0
        }
    }

    fn look() -> Look {
        Look::from_theme(Rgba::rgb(255, 255, 255), Rgba::rgb(27, 27, 27), None, None, None, false)
    }

    #[test]
    fn columns_are_laid_out_and_found_under_the_mouse() {
        let mut c = Chart::new();
        c.title = "Sales".into();
        c.data = Data::parse("Month, Sales, Cost\nJan, 120, 80\nFeb, 150, 95\nMar, 135, 90");
        let mut s = Count::default();
        let all = Rect::new(0.0, 0.0, 400.0, 300.0);
        c.draw(&mut s, all, 1.0, &look(), &|w| w.to_string());
        assert!(s.words.contains(&"Sales".to_string()) && s.words.contains(&"Feb".to_string()) && s.words.contains(&"Cost".to_string()), "{:?}", s.words);
        // Six columns, a legend's two marks, the background and the lines across.
        assert!(s.rects > 6 + 2 + 1, "{}", s.rects);
        let mid = c.xs[1];
        assert_eq!(c.hit(mid, 200.0), Some(1));
        assert_eq!(c.hit(mid, 1.0), None, "above the plot");
        // The values there show in a box.
        c.hot = Some(1);
        let mut s = Count::default();
        c.draw(&mut s, all, 1.0, &look(), &|w| w.to_string());
        assert!(s.words.contains(&"150".to_string()) && s.words.contains(&"95".to_string()), "{:?}", s.words);
    }

    #[test]
    fn a_doughnut_has_its_total_and_slices() {
        let mut c = Chart::new();
        c.kind = Type::Doughnut;
        c.data = Data::parse("Fruit, Kg\nMango, 30\nDurian, 10");
        let mut s = Count::default();
        c.draw(&mut s, Rect::new(0.0, 0.0, 400.0, 300.0), 1.0, &look(), &|w| if w == "Total" { "รวม".into() } else { w.into() });
        assert_eq!(s.pies, 2);
        assert!(s.words.contains(&"รวม".to_string()) && s.words.contains(&"40".to_string()) && s.words.contains(&"75%".to_string()), "{:?}", s.words);
        let (cx, cy, rad) = c.center;
        // Mango starts at the top and goes round to the right: three quarters of the circle.
        assert_eq!(c.hit(cx + rad * 0.8, cy), Some(0));
        assert_eq!(c.hit(cx, cy), None, "the hole");
    }

    #[test]
    fn nothing_to_show_says_so() {
        let mut c = Chart::new();
        let mut s = Count::default();
        c.draw(&mut s, Rect::new(0.0, 0.0, 200.0, 100.0), 1.0, &look(), &|w| w.to_string());
        assert_eq!(s.words, ["No data yet"]);
    }
}
