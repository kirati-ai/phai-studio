//! A box tree as an HTML page, for checking the engine against a browser
//! (tools/chrome-check.py, docs/chrome-check.md). Each box is an element with `data-n` = its
//! `NodeId` and every property it has written inline (nothing is left to inherit: writing-mode,
//! direction and visibility are written on each box). The root is `<html>`, `<body>` is
//! `display: contents`. A text run is an `inline-flex` placeholder whose min-content and
//! max-content widths, line height and baseline are the run's metrics (font-size 0, so no
//! strut). A replaced box is an `<img>` of an SVG with the natural size.
//!
//! With `PHAI_LAYOUT_DUMP=<folder>` set, `T::layout` writes each layout it does as
//! `<folder>/<test file>__<test>__<n>.json`: the page, the viewport, and every box's border box.
#![allow(dead_code)]

use std::cell::Cell;
use std::fmt::Write as _;

use phai_layout::*;

/// Trees larger than this are not dumped (the speed tests).
const MAX_BOXES: usize = 3000;
/// Trees deeper than this are not dumped.
const MAX_DEPTH: u32 = 500;
/// Layouts dumped per test at most.
const MAX_PER_TEST: u32 = 20;

fn n(v: f64) -> String {
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

fn au(a: Au) -> String {
    format!("{}px", n(a.to_f64_px()))
}

fn lp(v: LengthPercentage) -> String {
    match v.percent {
        None => au(v.length),
        Some(p) if v.length.is_zero() => format!("{}%", n(p as f64)),
        Some(p) => format!("calc({} + {}%)", au(v.length), n(p as f64)),
    }
}

fn size(s: Size) -> String {
    match s {
        Size::Auto => "auto".into(),
        Size::None => "none".into(),
        Size::Length(l) => au(l),
        Size::Percent(p) => format!("{}%", n(p as f64)),
        Size::Calc(l, p) => format!("calc({} + {}%)", au(l), n(p as f64)),
        Size::MinContent => "min-content".into(),
        Size::MaxContent => "max-content".into(),
        Size::FitContent(None) => "fit-content".into(),
        Size::FitContent(Some(v)) => format!("fit-content({})", lp(v)),
        Size::Stretch => "stretch".into(),
    }
}

fn margin(m: Margin) -> String {
    match m {
        Margin::Auto => "auto".into(),
        Margin::LengthPercentage(v) => lp(v),
    }
}

fn inset(m: Inset) -> String {
    match m {
        Inset::Auto => "auto".into(),
        Inset::LengthPercentage(v) => lp(v),
    }
}

fn safety(s: AlignSafety) -> &'static str {
    match s {
        AlignSafety::Default => "",
        AlignSafety::Safe => "safe ",
        AlignSafety::Unsafe => "unsafe ",
    }
}

/// An enum's CSS keyword from its Rust name: `FlexStart` is `flex-start` (so variants added
/// to the engine's enums later are written too).
fn kw<T: std::fmt::Debug>(v: T) -> String {
    let d = format!("{:?}", v);
    let mut o = String::new();
    for (i, c) in d.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                o.push('-');
            }
            o.push(c.to_ascii_lowercase());
        } else {
            o.push(c);
        }
    }
    match o.as_str() {
        "last-baseline" => "last baseline".into(),
        "first-baseline" => "first baseline".into(),
        _ => o,
    }
}

fn content_alignment(c: ContentAlignment) -> String {
    format!("{}{}", safety(c.safety), kw(c.position))
}

fn self_alignment(c: SelfAlignment) -> String {
    format!("{}{}", safety(c.safety), kw(c.position))
}

fn overflow(o: Overflow) -> String {
    kw(o)
}

fn writing_mode(w: WritingMode) -> String {
    let b = kw(w.block_flow);
    let d = kw(w.direction);
    format!("writing-mode:{b};direction:{d};")
}

fn sides<T: Copy>(p: &PhysicalSides<T>, f: impl Fn(T) -> String) -> String {
    format!("{} {} {} {}", f(p.top), f(p.right), f(p.bottom), f(p.left))
}

/// The inline style of a box.
pub fn css(s: &Style) -> String {
    let mut o = String::new();
    let outer = kw(s.display_outer);
    let inner = kw(s.display_inner);
    match s.display_box {
        DisplayBox::None => o.push_str("display:none;"),
        DisplayBox::Contents => o.push_str("display:contents;"),
        DisplayBox::Normal => match s.table_part {
            TablePart::None => {
                let _ = write!(o, "display:{outer} {inner};");
            }
            p => {
                let _ = write!(o, "display:table-{};", kw(p));
            }
        },
    }
    // The table properties (style_table.rs); a cell's or column's span is an attribute
    // (`span_attrs`), as only HTML gives it.
    let _ = write!(
        o,
        "table-layout:{};border-collapse:{};border-spacing:{} {};caption-side:{};empty-cells:{};",
        kw(s.table_layout),
        kw(s.border_collapse),
        au(s.border_spacing.horizontal),
        au(s.border_spacing.vertical),
        kw(s.caption_side),
        kw(s.empty_cells)
    );
    let pos = kw(s.position);
    let float = kw(s.float);
    let clear = kw(s.clear);
    let bs = if s.box_sizing == BoxSizing::BorderBox { "border-box" } else { "content-box" };
    let _ = write!(o, "position:{pos};float:{float};clear:{clear};box-sizing:{bs};");
    let _ = write!(
        o,
        "width:{};height:{};min-width:{};min-height:{};max-width:{};max-height:{};",
        size(s.width),
        size(s.height),
        size(s.min_width),
        size(s.min_height),
        size(s.max_width),
        size(s.max_height)
    );
    let _ = write!(o, "margin:{};padding:{};", sides(&s.margin, margin), sides(&s.padding, lp));
    let bstyle = match s.border_style {
        Some(b) => sides(&b, kw),
        None => "solid".into(),
    };
    let _ = write!(o, "border-style:{bstyle};border-color:transparent;border-width:{};", sides(&s.border_width, au));
    o.push_str(&writing_mode(s.writing_mode));
    let _ = write!(o, "overflow-x:{};overflow-y:{};", overflow(s.overflow_x), overflow(s.overflow_y));
    let ar = match (s.aspect_ratio.auto, s.aspect_ratio.ratio) {
        (_, None) => "auto".to_string(),
        (true, Some(r)) => format!("auto {}", n(r as f64)),
        (false, Some(r)) => n(r as f64),
    };
    let _ = write!(o, "aspect-ratio:{ar};");
    let _ = write!(o, "top:{};right:{};bottom:{};left:{};", inset(s.inset.top), inset(s.inset.right), inset(s.inset.bottom), inset(s.inset.left));
    let fd = kw(s.flex_direction);
    let fw = kw(s.flex_wrap);
    let basis = match s.flex_basis {
        FlexBasis::Content => "content".to_string(),
        FlexBasis::Size(z) => size(z),
    };
    let _ = write!(
        o,
        "flex-direction:{fd};flex-wrap:{fw};flex-grow:{};flex-shrink:{};flex-basis:{basis};order:{};",
        n(s.flex_grow as f64),
        n(s.flex_shrink as f64),
        s.order
    );
    let _ = write!(
        o,
        "justify-content:{};align-content:{};align-items:{};align-self:{};row-gap:{};column-gap:{};",
        content_alignment(s.justify_content),
        content_alignment(s.align_content),
        self_alignment(s.align_items),
        self_alignment(s.align_self),
        if s.row_gap_normal { "normal".to_string() } else { lp(s.row_gap) },
        if s.column_gap_normal { "normal".to_string() } else { lp(s.column_gap) }
    );
    let vis = kw(s.visibility);
    let _ = write!(o, "justify-items:{};justify-self:{};visibility:{vis};", self_alignment(s.justify_items), self_alignment(s.justify_self));
    grid_css(s, &mut o);
    font_css(&s.inline, &mut o);
    o
}

/// The font (Ahem, whose ascent 0.8 em and descent 0.2 em are those of the engine's
/// `SimpleShaper`, so struts and `line-height: normal` agree; tools/chrome-check.py loads it),
/// `line-height` and `vertical-align`.
fn font_css(i: &InlineStyle, o: &mut String) {
    let lh = match i.line_height {
        LineHeight::Normal => "normal".to_string(),
        LineHeight::Number(f) => n(f as f64),
        LineHeight::Length(l) => au(l),
    };
    let va = match i.vertical_align {
        VerticalAlign::Length(l) => au(l),
        VerticalAlign::Percent(p) => format!("{}%", n(p as f64)),
        other => kw(other),
    };
    let _ = write!(o, "font-family:Ahem;font-size:{};line-height:{lh};vertical-align:{va};", au(i.font.size));
    // Ahem's glyphs and space are 1 em wide; the test shapers' letters are 0.5 em and their
    // space 0.25 em: letter-spacing and word-spacing take the difference.
    let _ = write!(o, "letter-spacing:calc(-0.5em + {});word-spacing:calc(-0.25em + {});", au(i.letter_spacing), au(i.word_spacing));
    let wrap = match i.text_wrap_mode {
        TextWrapMode::Wrap => "wrap",
        TextWrapMode::NoWrap => "nowrap",
    };
    let tab = match i.tab_size {
        TabSize::Spaces(k) => n(k as f64),
        TabSize::Length(l) => au(l),
    };
    let ti = &i.text_indent;
    let _ = write!(
        o,
        "white-space-collapse:{};text-wrap-mode:{wrap};text-align:{};text-align-last:{};text-indent:{}{}{};word-break:{};line-break:{};overflow-wrap:{};tab-size:{tab};",
        kw(i.white_space_collapse),
        kw(i.text_align),
        kw(i.text_align_last),
        lp(ti.length),
        if ti.hanging { " hanging" } else { "" },
        if ti.each_line { " each-line" } else { "" },
        kw(i.word_break),
        kw(i.line_break),
        kw(i.overflow_wrap)
    );
}

/// Whether Chrome with Ahem can lay the tree out as the engine's test shapers do: font 0 only
/// (font 1 has other metrics), and no Thai, combining marks or ideographs (Ahem has no such
/// glyphs, and the shapers' Thai dictionary is their own).
pub fn checkable(tree: &BoxTree, root: NodeId) -> bool {
    let mut stack = vec![root];
    while let Some(id) = stack.pop() {
        if tree.style(id).inline.font.id != 0 {
            return false;
        }
        if let NodeKind::Run = tree.kind(id) {
            let drawable = |c: char| c.is_ascii_graphic() || matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{a0}' | '\u{200b}');
            if !tree.text(id).chars().all(drawable) {
                return false;
            }
        }
        stack.extend_from_slice(tree.children(id));
    }
    true
}

/// A container whose children include measured text (`NodeKind::Text`): the engine gives each
/// such run a line of its own with no strut, so the container's strut is taken away.
fn no_strut_for_measured_text(tree: &BoxTree, id: NodeId) -> &'static str {
    if tree.children(id).iter().any(|&c| matches!(tree.kind(c), NodeKind::Text(_))) {
        "font-size:0;line-height:0;"
    } else {
        ""
    }
}

fn breadth(b: TrackBreadth) -> String {
    match b {
        TrackBreadth::Length(v) => lp(v),
        TrackBreadth::Fr(f) => format!("{}fr", n(f as f64)),
        TrackBreadth::MinContent => "min-content".into(),
        TrackBreadth::MaxContent => "max-content".into(),
        TrackBreadth::Auto => "auto".into(),
    }
}

fn track_size(t: &TrackSize) -> String {
    match *t {
        TrackSize::Breadth(b) => breadth(b),
        TrackSize::MinMax(a, b) => format!("minmax({}, {})", breadth(a), breadth(b)),
        TrackSize::FitContent(v) => format!("fit-content({})", lp(v)),
    }
}

fn ident(name: &str) -> String {
    // Names in the tests are plain identifiers; anything else is escaped as CSS asks.
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_string() } else { format!("\\{:x} ", c as u32) }).collect()
}

fn track_list(list: &[TrackComponent]) -> String {
    let parts: Vec<String> = list
        .iter()
        .map(|c| match c {
            TrackComponent::Names(names) => format!("[{}]", names.iter().map(|x| ident(x)).collect::<Vec<_>>().join(" ")),
            TrackComponent::Track(t) => track_size(t),
            TrackComponent::Repeat(count, inner) => {
                let k = match count {
                    RepeatCount::Count(k) => k.to_string(),
                    RepeatCount::AutoFill => "auto-fill".into(),
                    RepeatCount::AutoFit => "auto-fit".into(),
                };
                format!("repeat({k}, {})", track_list(inner))
            }
        })
        .collect();
    parts.join(" ")
}

fn template(t: &GridTemplate) -> String {
    match t {
        GridTemplate::None => "none".into(),
        GridTemplate::Tracks(list) if list.is_empty() => "none".into(),
        GridTemplate::Tracks(list) => track_list(list),
        GridTemplate::Subgrid(names) => format!("subgrid {}", track_list(names)).trim_end().to_string(),
    }
}

fn grid_line(l: &GridLine) -> String {
    match l {
        GridLine::Auto => "auto".into(),
        GridLine::Line(k, None) => k.to_string(),
        GridLine::Line(k, Some(name)) => format!("{k} {}", ident(name)),
        GridLine::Span(k, None) => format!("span {k}"),
        GridLine::Span(k, Some(name)) => format!("span {k} {}", ident(name)),
        GridLine::Ident(name) => ident(name),
    }
}

/// The grid properties (css-grid-2 §7-§8).
fn grid_css(s: &Style, o: &mut String) {
    let areas = match &s.grid_template_areas {
        None => "none".to_string(),
        Some(a) => {
            let mut cells = vec![vec![".".to_string(); a.columns as usize]; a.rows as usize];
            for area in &a.areas {
                for r in area.row_start..area.row_end {
                    for c in area.column_start..area.column_end {
                        cells[r as usize][c as usize] = ident(&area.name);
                    }
                }
            }
            cells.iter().map(|row| format!("'{}'", row.join(" "))).collect::<Vec<_>>().join(" ")
        }
    };
    let auto = |a: &AutoTracks| a.list().iter().map(track_size).collect::<Vec<_>>().join(" ");
    let flow = format!("{}{}", if s.grid_auto_flow.column { "column" } else { "row" }, if s.grid_auto_flow.dense { " dense" } else { "" });
    let _ = write!(
        o,
        "grid-template-columns:{};grid-template-rows:{};grid-template-areas:{areas};grid-auto-columns:{};grid-auto-rows:{};grid-auto-flow:{flow};grid-row-start:{};grid-row-end:{};grid-column-start:{};grid-column-end:{};",
        template(&s.grid_template_columns),
        template(&s.grid_template_rows),
        auto(&s.grid_auto_columns),
        auto(&s.grid_auto_rows),
        grid_line(&s.grid_row_start),
        grid_line(&s.grid_row_end),
        grid_line(&s.grid_column_start),
        grid_line(&s.grid_column_end)
    );
}

/// A text run, as the engine lays it out until inline layout (one line of the run's metrics):
/// an inline-block whose min-content and max-content sizes come from a zero-height float of
/// pieces (the widest `min_inline`, all of them `max_inline`; floats count in intrinsic sizes
/// and give no baseline), whose block size is the line's (`block`), and whose only line box holds
/// a zero-width box `baseline` tall, so its first and last baselines are both `baseline`. All in
/// logical properties: it takes its parent's writing mode. An empty run (no width, no height) is
/// an empty inline, which makes no line box (CSS 2.2 §9.4.2).
fn text_html(id: NodeId, m: &TextMetrics, out: &mut String) {
    if m.max_inline.is_zero() && m.block.is_zero() {
        let _ = write!(out, "<span data-n=\"{}\"></span>", id.0);
        return;
    }
    let _ = write!(
        out,
        "<span data-n=\"{}\" style=\"display:inline-block;min-block-size:{};vertical-align:baseline\">\
         <span style=\"float:inline-start;display:flex;flex-wrap:wrap;block-size:0\">",
        id.0,
        au(m.block)
    );
    let piece = |w: Au| format!("<span style=\"display:block;flex:none;inline-size:{};block-size:0\"></span>", au(w));
    let max = m.max_inline.max(m.min_inline);
    let min = if m.min_inline.is_zero() { max } else { m.min_inline };
    if !max.is_zero() {
        out.push_str(&piece(min));
        let mut left = max - min;
        while left > Au::ZERO {
            let w = if left < min { left } else { min };
            out.push_str(&piece(w));
            left = left - w;
        }
    }
    let _ = write!(out, "</span><span style=\"display:inline-block;inline-size:0;block-size:{}\"></span></span>", au(m.baseline));
}

/// A replaced box: an SVG image with the natural width, height and ratio given (none of them:
/// the 300 x 150 default, css-images-3 §4.3).
fn replaced_html(id: NodeId, s: &Style, ns: &NaturalSize, out: &mut String) {
    let mut svg = String::from("%3Csvg xmlns='http://www.w3.org/2000/svg'");
    if let Some(w) = ns.width {
        let _ = write!(svg, " width='{}'", n(w.to_f64_px()));
    }
    if let Some(h) = ns.height {
        let _ = write!(svg, " height='{}'", n(h.to_f64_px()));
    }
    match (ns.ratio, ns.width, ns.height) {
        (Some(r), _, _) => {
            let _ = write!(svg, " viewBox='0 0 {} 1'", n(r as f64));
        }
        (None, Some(w), Some(h)) if w.0 > 0 && h.0 > 0 => {
            let _ = write!(svg, " viewBox='0 0 {} {}'", n(w.to_f64_px()), n(h.to_f64_px()));
        }
        _ => {}
    }
    svg.push_str("%3E%3C/svg%3E");
    let _ = write!(out, "<img data-n=\"{}\" style=\"{}\" src=\"data:image/svg+xml,{}\">", id.0, css(s), svg);
}

/// The children of a container. Until inline layout, the engine lays each text run out as a
/// line of its own; two runs side by side in HTML would share a line, so a `<br>` goes between
/// them (in a block container only: in a flex container each is an item already).
fn children_html(tree: &BoxTree, id: NodeId, out: &mut String) {
    let flow = matches!(tree.style(id).display_inner, DisplayInner::Flow | DisplayInner::FlowRoot);
    let mut last_text = false;
    for &c in tree.children(id) {
        let text = matches!(tree.kind(c), NodeKind::Text(_));
        if flow && text && last_text {
            out.push_str("<br>");
        }
        last_text = text;
        box_html(tree, c, out);
    }
}

fn box_html(tree: &BoxTree, id: NodeId, out: &mut String) {
    match tree.kind(id) {
        NodeKind::Text(m) => text_html(id, &m, out),
        NodeKind::Replaced(ns) => replaced_html(id, tree.style(id), &ns, out),
        // A run of text (inline.rs): its text, escaped, in a span with the run's text style (an
        // inline box with no border, padding or margin and the run's own font adds nothing to
        // the line that the text does not), so Chrome's rects of it are the run's fragments.
        NodeKind::Run => {
            let mut st = String::new();
            font_css(&tree.style(id).inline, &mut st);
            // Text has no vertical-align of its own: it sits on its parent's baseline.
            if let Some(a) = st.find("vertical-align:") {
                let b = a + st[a..].find(';').map_or(st.len() - a, |e| e + 1);
                st.replace_range(a..b, "");
            }
            let _ = write!(out, "<span data-n=\"{}\" style=\"{}\">", id.0, st);
            for c in tree.text(id).chars() {
                match c {
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    '&' => out.push_str("&amp;"),
                    // A word separator to Chrome (word-spacing applies), a letter (0.5 em) to the
                    // test shapers: its span takes back the -0.25 em.
                    '\u{a0}' => {
                        let _ = write!(out, "<span style=\"word-spacing:{}\">\u{a0}</span>", au(tree.style(id).inline.word_spacing));
                    }
                    c => out.push(c),
                }
            }
            out.push_str("</span>");
        }
        NodeKind::Container => {
            let _ = write!(
                out,
                "<div data-n=\"{}\"{} style=\"{}{}\">",
                id.0,
                span_attrs(tree.style(id)),
                css(tree.style(id)),
                no_strut_for_measured_text(tree, id)
            );
            children_html(tree, id, out);
            out.push_str("</div>");
        }
    }
}

/// A cell's `colspan` and `rowspan`, a column's `span`: only `<td>` and `<col>` take them, and
/// the HTML parser drops those outside a table, so the box is a `<div>` with `data-` spans
/// that `SPAN_SCRIPT` makes a `<td>` or `<col>` (with every attribute and child) once parsed.
fn span_attrs(s: &Style) -> String {
    match s.table_part {
        TablePart::Cell if s.col_span > 1 || s.row_span != 1 => {
            format!(" data-colspan=\"{}\" data-rowspan=\"{}\"", s.col_span.max(1), s.row_span)
        }
        TablePart::Column | TablePart::ColumnGroup if s.col_span > 1 => format!(" data-span=\"{}\"", s.col_span),
        _ => String::new(),
    }
}

const SPAN_SCRIPT: &str = "<script>for(const e of document.querySelectorAll('[data-colspan],[data-span]')){\
const g=e.style.display==='table-column-group',t=document.createElement(e.dataset.span?(g?'colgroup':'col'):'td');\
for(const a of e.attributes)t.setAttribute(a.name,a.value);\
if(e.dataset.span)t.span=+e.dataset.span;else{t.colSpan=+e.dataset.colspan;t.rowSpan=+e.dataset.rowspan;}\
while(e.firstChild)t.appendChild(e.firstChild);e.replaceWith(t);}</script>";

/// The whole tree as a page: `root` is `<html>`.
pub fn page(tree: &BoxTree, root: NodeId) -> String {
    let mut out = String::from("<!DOCTYPE html><html data-n=\"");
    let st = tree.style(root);
    let mut root_css = css(st);
    root_css.push_str(no_strut_for_measured_text(tree, root));
    // The root's overflow goes to the viewport (css-overflow-3 §3.3): hidden, so no scroll bar
    // takes from the viewport, unless the root sets its own.
    if st.overflow_x == Overflow::Visible && st.overflow_y == Overflow::Visible {
        root_css.push_str("overflow:hidden;");
    }
    let _ = write!(out, "{}\" style=\"{}\"><head><meta charset=\"utf-8\"><style>body{{display:contents}}</style></head><body>", root.0, root_css);
    if let NodeKind::Container = tree.kind(root) {
        children_html(tree, root, &mut out);
    }
    if out.contains(" data-colspan=") || out.contains(" data-span=") {
        out.push_str(SPAN_SCRIPT);
    }
    out.push_str("</body></html>");
    out
}

fn json_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

thread_local! {
    static COUNT: Cell<u32> = const { Cell::new(0) };
}

/// Writes one layout when `PHAI_LAYOUT_DUMP` is set. `module` is the caller's `module_path!()`
/// (its first part names the test file); the test is the thread's name (libtest names each
/// test's thread after it).
pub fn dump(module: &str, tree: &BoxTree, root: NodeId, w: i32, h: i32, doc: &DocumentLayout) {
    let Some(dir) = std::env::var_os("PHAI_LAYOUT_DUMP") else { return };
    let boxes = doc.boxes();
    // The HTML parser stops nesting at 512 elements (HTML "the stack of open elements"): a
    // deeper tree would not be the same tree in the browser.
    if boxes.len() > MAX_BOXES || boxes.iter().any(|b| b.depth > MAX_DEPTH) || !checkable(tree, root) {
        return;
    }
    let file = module.split("::").next().unwrap_or("tests");
    let thread = std::thread::current();
    let test = thread.name().unwrap_or("unnamed").to_string();
    let k = COUNT.with(|c| {
        let v = c.get();
        c.set(v + 1);
        v
    });
    // A test that lays out thousands of times (the long-session tests) gives its first few.
    if k >= MAX_PER_TEST {
        return;
    }
    let mut j = String::new();
    let _ = write!(
        j,
        "{{\"file\":{},\"test\":{},\"index\":{},\"viewport\":[{},{}],\"root\":{},\"html\":{},\"boxes\":[",
        json_str(file),
        json_str(&test),
        k,
        w,
        h,
        root.0,
        json_str(&page(tree, root))
    );
    for (i, b) in boxes.iter().enumerate() {
        let r = b.border_box;
        let kind = match tree.kind(b.node) {
            NodeKind::Container => "box",
            NodeKind::Text(_) => "text",
            NodeKind::Replaced(_) => "replaced",
            NodeKind::Run => "run",
        };
        let _ = write!(
            j,
            "{}{{\"n\":{},\"kind\":\"{}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
            if i > 0 { "," } else { "" },
            b.node.0,
            kind,
            n(r.x().to_f64_px()),
            n(r.y().to_f64_px()),
            n(r.width().to_f64_px()),
            n(r.height().to_f64_px())
        );
    }
    j.push_str("]}");
    let safe: String = test.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    let path = std::path::Path::new(&dir).join(format!("{file}__{safe}__{k}.json"));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(path, j);
}
