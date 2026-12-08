//! A form for Phai OS (`platform = "phai"`) on the designer's canvas: drawn with phai-surface as
//! Phai OS will draw it (water-drop glass, the nav pill, capsule buttons, the liquid tube), not as
//! Windows controls. The controls' windows are still made, so choosing, dragging and sizing work
//! as for any form, but they show nothing: the surface paints the form from where they are.
//!
//! Words are Windows' own text (GDI shapes Thai), drawn as a coverage mask into phai-surface's
//! Pixels. Icons are the project's own SVG icons (icons.rs: the folder its `.phj` names), drawn
//! with phai-icon as Phai OS draws them; the nearest glyph of Windows' icon font stands in for
//! one the project does not have, a dot when there is none.

use phai_form::{FormFile, Kind};
use phai_surface::{Control, Form, Live, Painter, Pixels, Rect};
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi;

/// The kind phai-surface draws for a control of the form, if it draws one.
pub fn kind_of(k: Kind) -> Option<phai_surface::Kind> {
    Some(match phai_form::surface::kind_of(k)? {
        "Label" => phai_surface::Kind::Label,
        "Button" => phai_surface::Kind::Button,
        "Picture" => phai_surface::Kind::Picture,
        "Progress" => phai_surface::Kind::Progress,
        "Edit" => phai_surface::Kind::Edit,
        "Text" => phai_surface::Kind::Text,
        "Tabs" => phai_surface::Kind::Tabs,
        "List" => phai_surface::Kind::List,
        "Combo" => phai_surface::Kind::Combo,
        // Look 2: a switch or tick box, a slider (they were drawn as empty panels)
        "Check" => phai_surface::Kind::Check,
        "Slider" => phai_surface::Kind::Slider,
        _ => phai_surface::Kind::Panel,
    })
}

/// The glyph of Windows' icon font that stands in for a Phai icon (phai-os assets/icons).
fn stand_in(name: &str) -> Option<u16> {
    use phai_ui::icon::glyph::by_name;
    let n = name.trim_end_matches("-16");
    by_name(match n {
        "ok" => "CHECKBOX",
        "memory" => "MONITOR",
        "add" => "NEW",
        "network" => "GLOBE",
        "clock" => "TIMER",
        "user" => "KEY",
        "backup" | "save" => "SAVE",
        "update" | "restart" => "REFRESH",
        "power" => "STOP",
        "settings" => "SETTINGS",
        "folder" => "FOLDER",
        "search" => "SEARCH",
        "doc" | "document" => "DOCUMENT",
        "picture" | "image" => "PICTURE",
        "database" => "DATABASE",
        "chart" => "CHART",
        other => other,
    })
}

/// phai-surface's Pixels with Windows' text and icons.
pub struct GdiPaint {
    pub px: Pixels,
    dc: Gdi::HDC,
    /// The project's icon folder.
    icons: Option<std::path::PathBuf>,
}

impl GdiPaint {
    pub fn new(w: i32, h: i32, scale: f32) -> GdiPaint {
        let dc = unsafe { Gdi::CreateCompatibleDC(None) };
        GdiPaint { px: Pixels::new(w, h, scale), dc, icons: None }
    }

    fn font(&self, size: f32, bold: bool) -> Gdi::HFONT {
        let mut lf = Gdi::LOGFONTW { lfHeight: -((size * self.px.scale).round() as i32).max(1), lfWeight: if bold { 700 } else { 400 }, lfQuality: Gdi::ANTIALIASED_QUALITY, lfCharSet: Gdi::DEFAULT_CHARSET, ..Default::default() };
        for (i, u) in "Leelawadee UI".encode_utf16().enumerate() {
            lf.lfFaceName[i] = u;
        }
        unsafe { Gdi::CreateFontIndirectW(&lf) }
    }

    /// Device width and height of words, and the font's ascent.
    fn measure(&self, s: &str, size: f32, bold: bool) -> (i32, i32, i32) {
        let w16: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let font = self.font(size, bold);
            let old = Gdi::SelectObject(self.dc, font.into());
            let mut sz = SIZE::default();
            let _ = Gdi::GetTextExtentPoint32W(self.dc, &w16, &mut sz);
            let mut tm = Gdi::TEXTMETRICW::default();
            let _ = Gdi::GetTextMetricsW(self.dc, &mut tm);
            Gdi::SelectObject(self.dc, old);
            let _ = Gdi::DeleteObject(font.into());
            (sz.cx, sz.cy.max(tm.tmHeight), tm.tmAscent)
        }
    }
}

impl Drop for GdiPaint {
    fn drop(&mut self) {
        unsafe {
            let _ = Gdi::DeleteDC(self.dc);
        }
    }
}

/// A 32-bit top-down DIB section of `w` by `h`, selected into `dc`: its bits, and what to put back.
unsafe fn dib(dc: Gdi::HDC, w: i32, h: i32) -> Option<(Gdi::HBITMAP, *mut u8, Gdi::HGDIOBJ)> {
    let info = Gdi::BITMAPINFO { bmiHeader: Gdi::BITMAPINFOHEADER { biSize: std::mem::size_of::<Gdi::BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: Gdi::BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let bmp = unsafe { Gdi::CreateDIBSection(Some(dc), &info, Gdi::DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() {
        let _ = unsafe { Gdi::DeleteObject(bmp.into()) };
        return None;
    }
    let old = unsafe { Gdi::SelectObject(dc, bmp.into()) };
    Some((bmp, bits as *mut u8, old))
}

impl Painter for GdiPaint {
    fn fill(&mut self, r: Rect, color: u32) {
        self.px.fill(r, color);
    }
    fn clip(&mut self, r: Option<Rect>) {
        self.px.set_clip(r);
    }
    fn round(&mut self, r: Rect, radius: f32, paint: &mut dyn FnMut(i32, i32, f32) -> u32) {
        self.px.round(r, radius, paint);
    }
    fn glass(&mut self, r: Rect, radius: f32, dark: f32, glow: f32) {
        self.px.glass(r, radius, dark, glow);
    }
    fn image(&mut self, rgba: &[u8], w: usize, h: usize, dest: Rect) {
        self.px.image(rgba, w, h, dest);
    }
    fn text(&mut self, s: &str, size: f32, x: i32, baseline: i32, color: (u8, u8, u8), bold: bool) -> f32 {
        let (tw, th, ascent) = self.measure(s, size, bold);
        if tw <= 0 || th <= 0 {
            return 0.0;
        }
        let (mw, mh) = (tw + 4, th + 4);
        let w16: Vec<u16> = s.encode_utf16().collect();
        let mut cov = vec![0u8; (mw * mh) as usize];
        unsafe {
            if let Some((bmp, bits, old_bmp)) = dib(self.dc, mw, mh) {
                let font = self.font(size, bold);
                let old = Gdi::SelectObject(self.dc, font.into());
                Gdi::SetBkMode(self.dc, Gdi::TRANSPARENT);
                Gdi::SetTextColor(self.dc, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
                let _ = Gdi::TextOutW(self.dc, 2, 2, &w16);
                let _ = Gdi::GdiFlush();
                let src = std::slice::from_raw_parts(bits, (mw * mh * 4) as usize);
                for (i, c) in cov.iter_mut().enumerate() {
                    *c = src[i * 4 + 1]; // green: grey text has it the same in each
                }
                Gdi::SelectObject(self.dc, old);
                let _ = Gdi::DeleteObject(font.into());
                Gdi::SelectObject(self.dc, old_bmp);
                let _ = Gdi::DeleteObject(bmp.into());
            }
        }
        let s = self.px.scale;
        self.px.mask(&cov, mw, mh, (x as f32 * s).round() as i32 - 2, (baseline as f32 * s).round() as i32 - ascent - 2, color);
        tw as f32 / s
    }
    fn width(&mut self, s: &str, size: f32, bold: bool) -> f32 {
        self.measure(s, size, bold).0 as f32 / self.px.scale
    }
    fn icon_sized(&mut self, name: &str, r: Rect, color: (u8, u8, u8)) {
        // the project's icon drawn as large as the place (a dock's swollen tile), else as any icon
        let s = self.px.scale;
        let size = (r.w.min(r.h) as f32 * s).round() as i32;
        if let Some(cov) = self.icons.as_deref().and_then(|f| crate::icons::coverage(f, name, size)) {
            self.px.mask(&cov, size, size, (r.x as f32 * s).round() as i32, (r.y as f32 * s).round() as i32, color);
        } else {
            self.icon(name, r.x + (r.w - 16) / 2, r.y + (r.h - 16) / 2, color);
        }
    }
    fn icon(&mut self, name: &str, x: i32, y: i32, color: (u8, u8, u8)) {
        let s = self.px.scale;
        let size = (16.0 * s).round() as i32;
        let (dx, dy) = ((x as f32 * s).round() as i32, (y as f32 * s).round() as i32);
        if let Some(cov) = self.icons.as_deref().and_then(|f| crate::icons::coverage(f, name, size)) {
            self.px.mask(&cov, size, size, dx, dy, color);
            return;
        }
        let pixels = stand_in(name).and_then(|g| phai_ui::icon::glyph_pixels(g, size, phai_ui::theme::Color::rgb(255, 255, 255)));
        match pixels {
            Some(p) => {
                let cov: Vec<u8> = p.chunks(4).map(|c| c[3]).collect();
                self.px.mask(&cov, size, size, dx, dy, color);
            }
            None => {
                let c = phai_surface::rgba(color.0, color.1, color.2, 255);
                self.px.round(Rect::new(x + 5, y + 5, 6, 6), 3.0, &mut |_, _, _| c);
            }
        }
    }
}

/// The form as phai-surface draws it, each control where `rects` puts it (design pixels, in the
/// form's order: where the canvas's windows are now, so a drag shows as it goes); each control
/// that has a cursor (`cursor = "pointer"`) shows it at its bottom-right corner, drawn from the project's `cursors` folder as Phai OS will show it (phai-os's request 8).
/// `theme`: the form's theme file (its `theme` beside the form), laid over Phai OS's own look with
/// the controls' own looks over it, as the running program's `sheet()` has them.
#[cfg(test)]
pub fn picture_with(f: &FormFile, rects: &[[i32; 4]], scale: f32, icons: Option<&std::path::Path>, cursors: Option<&std::path::Path>, theme: Option<&std::path::Path>) -> Pixels {
    picture_in(f, rects, scale, icons, cursors, &theme_css_of(theme), None)
}

/// The theme with what it imports beside it (a pack the project carries) put in place.
fn theme_css_of(theme: Option<&std::path::Path>) -> String {
    theme
        .and_then(|t| {
            let css = std::fs::read_to_string(t).ok()?;
            let dir = t.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
            Some(phai_ui::theme::flatten(&css, &|n| std::fs::read_to_string(dir.join(n)).map_err(|e| e.to_string())).unwrap_or(css))
        })
        .unwrap_or_default()
}

/// As [`picture_with`], in the designer's language ([`language`]): the words of the tables beside
/// the form at `path` (`topbar.en.phs`), a red frame round each control they overflow.
pub fn picture_at(f: &FormFile, path: Option<&std::path::Path>, rects: &[[i32; 4]], scale: f32, icons: Option<&std::path::Path>, cursors: Option<&std::path::Path>, theme: Option<&std::path::Path>) -> Pixels {
    let words = table(f, path);
    picture_in(f, rects, scale, icons, cursors, &theme_css_of(theme), words.as_deref())
}

/// As [`picture_with`], the theme given as its words (the Theme Editor's, not saved yet).
pub fn picture_css(f: &FormFile, rects: &[[i32; 4]], scale: f32, icons: Option<&std::path::Path>, cursors: Option<&std::path::Path>, theme_css: &str) -> Pixels {
    picture_in(f, rects, scale, icons, cursors, theme_css, None)
}

// ---- the form in another language (its string tables, `topbar.en.phs`) ----

/// The language the designer shows forms for Phai OS in: empty for their own words (Thai).
static LANGUAGE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// The last table's text, kept while its file is unchanged: the canvas draws at every step of a
/// drag, and a file read each time would slow it.
type TableCache = Option<(std::path::PathBuf, Option<std::time::SystemTime>, String)>;
static TABLE: std::sync::Mutex<TableCache> = std::sync::Mutex::new(None);

/// The language the designer shows forms for Phai OS in ("" their own).
pub fn language() -> String {
    LANGUAGE.lock().map(|l| l.clone()).unwrap_or_default()
}

/// Shows forms for Phai OS in `lang` ("" their own words).
pub fn set_language(lang: &str) {
    if let Ok(mut l) = LANGUAGE.lock() {
        *l = lang.to_string();
    }
}

/// The language after the one shown, among the tables beside form `path`: its own words ("")
/// after the last, and when it has none.
pub fn next_language(path: Option<&std::path::Path>) -> String {
    let langs: Vec<String> = path.map(phai_form::strings::tables_beside).unwrap_or_default().into_iter().map(|t| t.0).collect();
    let now = language();
    match langs.iter().position(|l| *l == now) {
        Some(i) => langs.get(i + 1).cloned().unwrap_or_default(),
        None => langs.first().cloned().unwrap_or_default(),
    }
}

/// The words of form `f` (at `path`) in the designer's language, sorted by key; none in its own.
pub fn table(f: &FormFile, path: Option<&std::path::Path>) -> Option<Vec<(String, String)>> {
    let lang = language();
    if lang.is_empty() {
        return None;
    }
    let stem = path?.file_name()?.to_str().and_then(phai_form::form_stem)?.to_string();
    let file = path?.with_file_name(format!("{stem}.{lang}.phs"));
    let when = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
    let mut cache = TABLE.lock().ok()?;
    if !cache.as_ref().is_some_and(|(p, w, _)| *p == file && *w == when) {
        *cache = Some((file, when, std::fs::read_to_string(path?.with_file_name(format!("{stem}.{lang}.phs"))).unwrap_or_default()));
    }
    // the form as it is now (its keys change as it is edited), with the table's words
    Some(phai_form::strings::table_for(f, &lang, cache.as_ref().map(|c| c.2.as_str())))
}

/// What form `f` lacks in the designer's language, and how many of its controls' words overflow
/// them there: for the status bar (`ฟอร์มเป็นภาษา en: ยังไม่แปล 3 คำ`).
pub fn language_note(f: &FormFile, path: Option<&std::path::Path>) -> String {
    let lang = language();
    if lang.is_empty() {
        return "ฟอร์มแสดงเป็นภาษาของฟอร์มเอง (ไทย)".into();
    }
    let src = path.and_then(|p| {
        let stem = p.file_name()?.to_str().and_then(phai_form::form_stem)?.to_string();
        std::fs::read_to_string(p.with_file_name(format!("{stem}.{lang}.phs"))).ok()
    });
    let r = phai_form::strings::compare(f, &lang, src.as_deref().unwrap_or(""));
    let over = overflowing(f, &table(f, path).unwrap_or_default()).len();
    let mut s = format!("ฟอร์มแสดงเป็นภาษา {lang}");
    if src.is_none() {
        s += &format!(" (ยังไม่มีตาราง: phai-studio --words {lang} เขียนให้)");
    }
    if !r.missing.is_empty() {
        s += &format!(": ยังไม่แปล {} คำ", r.missing.len());
    }
    if over > 0 {
        s += &format!(", คำยาวเกินช่อง {over} ช่อง (กรอบแดง)");
    }
    s
}

/// The words of control `id` in `words` (sorted by key), if any.
fn word_of<'a>(words: &'a [(String, String)], id: &str) -> Option<&'a str> {
    let key = format!("{id}.Text");
    words.binary_search_by(|(k, _)| k.as_str().cmp(&key)).ok().map(|i| words[i].1.as_str()).filter(|w| !w.is_empty())
}

/// The controls (by place in the form) whose words in `words` are wider than they are: a button,
/// a label or a tick box on one line, measured as Windows draws the words.
pub fn overflowing(f: &FormFile, words: &[(String, String)]) -> Vec<usize> {
    let p = GdiPaint::new(1, 1, 1.0);
    f.control
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c.kind, Kind::Button | Kind::Label | Kind::Checkbox))
        .filter_map(|(i, c)| {
            let w = word_of(words, &c.id)?;
            if w.contains('\n') {
                return None;
            }
            let size = c.font_size.filter(|s| *s > 0).unwrap_or(14) as f32;
            let room = c.bounds?[2] - if c.kind == Kind::Label { 0 } else { 16 };
            (p.measure(w, size, c.bold.unwrap_or(false)).0 > room).then_some(i)
        })
        .collect()
}

/// As [`picture_css`], each control's words from `words` (the form in another language) when it
/// has them there, and a red frame round each whose words are wider than it.
pub fn picture_in(f: &FormFile, rects: &[[i32; 4]], scale: f32, icons: Option<&std::path::Path>, cursors: Option<&std::path::Path>, theme_css: &str, words: Option<&[(String, String)]>) -> Pixels {
    let [fw, fh] = f.form.size;
    let mut p = GdiPaint::new((fw as f32 * scale).round() as i32, (fh as f32 * scale).round() as i32, scale);
    p.icons = icons.map(std::path::Path::to_path_buf);
    // the window's inside on Phai OS: dark green glass over the grove, a little lighter at the top
    p.px.round(Rect::new(0, 0, fw, fh), 0.0, &mut |_, y, _| {
        let t = (y as f32 / fh.max(1) as f32).clamp(0.0, 1.0);
        phai_surface::rgba((14.0 - 6.0 * t) as u8, (34.0 - 12.0 * t) as u8, (24.0 - 9.0 * t) as u8, 255)
    });
    // each control's classes as its `_ui.rs` will have them (its cursor among them)
    // the form's controls where the canvas has them, then its toolbar's buttons (the Toolbar on
    // Phai OS: a row of flat icon buttons, phai_form::surface::toolbar_controls)
    let all: Vec<phai_form::Control> = f
        .control
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut c = c.clone();
            c.bounds = rects.get(i).copied().or(c.bounds);
            c
        })
        .chain(phai_form::surface::toolbar_controls(f))
        .collect();
    let classes: Vec<String> = all.iter().map(phai_form::surface::classes).collect();
    let controls: Vec<Control> = all
        .iter()
        .enumerate()
        .filter_map(|(i, c)| {
            Some(Control {
                kind: kind_of(c.kind)?,
                id: &c.id,
                text: words.and_then(|w| word_of(w, &c.id)).unwrap_or(c.text.as_deref().unwrap_or("")),
                bounds: c.bounds.unwrap_or([0, 0, 80, 24]),
                anchor: phai_surface::LEFT | phai_surface::TOP,
                class: classes[i].as_str(),
                image: c.image.as_deref().unwrap_or(""),
                font_size: c.font_size.unwrap_or(0),
                bold: c.bold.unwrap_or(false),
                on_click: c.on_click.as_deref().unwrap_or(""),
            })
        })
        .collect();
    let form = Form { name: &f.form.name, title: &f.form.title, size: f.form.size, controls: &controls };
    // as it opens: the first row of a page list chosen, a progress part way
    let mut live = Live::default();
    // its look: the form's theme, then its controls' own, over Phai OS's own (phai:os)
    live.css = phai_surface::sheet::layered(theme_css, &phai_form::surface::own_sheet(f));
    if let Some(first) = controls.iter().find(|c| c.is("nav")) {
        live.check_nav(&form, first.id);
    }
    // a dock: a few of the project's icons, the second swollen as under the pointer
    let mut springs = phai_surface::spring::Springs::default();
    for c in controls.iter().filter(|c| c.kind == phai_surface::Kind::Panel && c.is("dock")) {
        let mut names: Vec<String> = icons.map(crate::icons::list).unwrap_or_default().into_iter().map(|(n, _)| n).take(6).collect();
        if names.is_empty() {
            names = ["folder", "settings", "search", "document", "picture"].map(String::from).to_vec();
        }
        let items = names.iter().enumerate().map(|(i, n)| { let it = phai_surface::dock::Item::new(n.clone(), n.clone()).icon(n.clone()); if i == 0 { it.open(true) } else { it } }).collect();
        live.docks.insert(c.id.to_string(), phai_surface::Dock { items, programs: names.len() });
        springs.set(&format!("{}.{}#dock1", f.form.name, c.id), 1.0);
    }
    // a program panel: the project's icons as programs, a few pinned, in two groups
    for c in controls.iter().filter(|c| c.kind == phai_surface::Kind::Panel && c.is("launcher")) {
        let mut names: Vec<String> = icons.map(crate::icons::list).unwrap_or_default().into_iter().map(|(n, _)| n).take(12).collect();
        if names.is_empty() {
            names = ["folder", "settings", "search", "document", "picture", "terminal"].map(String::from).to_vec();
        }
        let apps = names.iter().enumerate().map(|(i, n)| phai_surface::launcher::App::new(n.clone(), n.clone()).icon(n.clone()).group(i % 2)).collect();
        let l = phai_surface::Launcher { apps, pinned: (0..names.len().min(4)).collect(), groups: vec!["เครื่องมือ".into(), "งานเอกสาร".into()], ..Default::default() };
        live.launchers.insert(c.id.to_string(), l);
    }
    // a check box as designed (`checked`), a slider where its value sits between its min and max
    for c in f.control.iter() {
        if c.checked == Some(true) {
            live.checked.insert(c.id.clone());
        }
        if c.kind == phai_form::Kind::Slider {
            let (lo, hi) = (c.min.unwrap_or(0), c.max.unwrap_or(100));
            let v = c.value.unwrap_or(lo);
            live.value.insert(c.id.clone(), if hi > lo { (v - lo) as f32 / (hi - lo) as f32 } else { 0.0 });
        }
    }
    for c in controls.iter().filter(|c| c.kind == phai_surface::Kind::Progress) {
        live.value.insert(c.id.to_string(), 0.6);
    }
    phai_surface::draw(&mut p, &form, Rect::new(0, 0, fw, fh), &live, Some(&springs));
    // floating words and the window's thin edge, as the running program shows them
    phai_surface::draw_over(&mut p, &form, Rect::new(0, 0, fw, fh), &live, None);
    phai_surface::edge(&mut p, Rect::new(0, 0, fw, fh), &live.theme);
    // words wider than their control in this language: a red frame round it
    if let Some(w) = words {
        for i in overflowing(f, w) {
            let Some([x, y, cw, ch]) = rects.get(i).copied().or(f.control[i].bounds) else { continue };
            let red = phai_surface::rgba(220, 50, 50, 255);
            for r in [Rect::new(x, y, cw, 2), Rect::new(x, y + ch - 2, cw, 2), Rect::new(x, y, 2, ch), Rect::new(x + cw - 2, y, 2, ch)] {
                p.px.fill(r, red);
            }
        }
    }
    if let Some(folder) = cursors {
        let px = (20.0 * scale).round() as usize;
        for c in &controls {
            let Some(shape) = c.cursor() else { continue };
            if let Some((rgba, _)) = crate::icons::cursor(folder, shape.css(), px) {
                let [x, y, w, h] = c.bounds;
                let (dx, dy) = (((x + w) as f32 * scale) as i32 - px as i32 - 2, ((y + h) as f32 * scale) as i32 - px as i32 - 2);
                p.px.picture(&rgba, px as i32, px as i32, dx, dy);
            }
        }
    }
    std::mem::replace(&mut p.px, Pixels::new(0, 0, 1.0))
}

/// Shows `pic` on `dc` at its top-left.
pub fn show(dc: Gdi::HDC, pic: &Pixels) {
    let info = Gdi::BITMAPINFO { bmiHeader: Gdi::BITMAPINFOHEADER { biSize: std::mem::size_of::<Gdi::BITMAPINFOHEADER>() as u32, biWidth: pic.w, biHeight: -pic.h, biPlanes: 1, biBitCount: 32, biCompression: Gdi::BI_RGB.0, ..Default::default() }, ..Default::default() };
    unsafe {
        Gdi::SetDIBitsToDevice(dc, 0, 0, pic.w as u32, pic.h as u32, 0, 0, 0, pic.h as u32, pic.px.as_ptr() as *const _, &info, Gdi::DIB_RGB_COLORS);
    }
}

/// Makes a control's window show nothing (an empty region) while it stays there to be chosen,
/// moved and sized.
pub fn hide_drawing(h: HWND) {
    unsafe {
        let rgn = Gdi::CreateRectRgn(0, 0, 0, 0);
        let _ = Gdi::SetWindowRgn(h, Some(rgn), false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Server Manager form drawn as on Phai OS: dark glass, the first row's pill lit emerald,
    /// Thai words drawn (pixels lit where the heading is), at the screen's scale.
    #[test]
    fn a_phai_form_is_drawn_in_glass() {
        let src = r#"
format = 1

[form]
name = "Try"
title = "ลอง"
size = [400, 200]
platform = "phai"

[[control]]
kind = "button"
id = "overview"
text = "ภาพรวม"
class = "nav"
image = "ok"
bounds = [10, 10, 150, 38]
on_click = "page_overview"

[[control]]
kind = "label"
id = "title"
text = "ภาพรวมของเครื่อง"
class = "heading"
bounds = [180, 10, 210, 36]

[[control]]
kind = "button"
id = "ok"
text = "ตกลง"
class = "primary"
bounds = [280, 150, 100, 34]
"#;
        let f = FormFile::parse(src).unwrap();
        let rects: Vec<[i32; 4]> = f.control.iter().map(|c| c.bounds.unwrap()).collect();
        let pic = picture_with(&f, &rects, 1.5, None, None, None);
        assert_eq!((pic.w, pic.h), (600, 300), "at the screen's scale");
        let green = |c: u32| (c >> 8 & 0xff) as i32 - (c >> 16 & 0xff) as i32;
        // the pill under the first row is emerald, lighter than the glass beside it
        let pill = pic.at((15.0 * 1.5) as i32, (29.0 * 1.5) as i32);
        let bare = pic.at((170.0 * 1.5) as i32, (100.0 * 1.5) as i32);
        assert!(green(pill) > green(bare) + 20, "pill {pill:08x} over glass {bare:08x}");
        // the heading's words: some pixels in its row are near white
        let lit = (180 * 3 / 2..390 * 3 / 2).flat_map(|x| (12 * 3 / 2..44 * 3 / 2).map(move |y| (x, y))).filter(|&(x, y)| pic.at(x, y) >> 16 & 0xff > 180).count();
        assert!(lit > 100, "the heading drawn: {lit} light pixels");
    }

    /// The form in another language in the designer: the table's words drawn in place of the
    /// Thai, a red frame round a button whose words are wider than it; the language steps through
    /// the tables beside the form and back to its own words.
    #[test]
    fn a_phai_form_is_shown_in_its_tables_languages() {
        let dir = std::env::temp_dir().join(format!("phai-view-words-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = "format = 1

[form]
name = \"W\"
title = \"ลอง\"
size = [300, 100]
platform = \"phai\"

[[control]]
kind = \"button\"
id = \"ok\"
text = \"ตกลง\"
bounds = [10, 10, 80, 40]

[[control]]
kind = \"button\"
id = \"wide\"
text = \"ลบ\"
bounds = [150, 10, 60, 40]
";
        let form = dir.join("w.phf");
        std::fs::write(&form, src).unwrap();
        std::fs::write(dir.join("w.en.phs"), "ok.Text = OK
wide.Text = Remove everything for good
").unwrap();
        std::fs::write(dir.join("w.lo.phs"), "ok.Text = ຕົກລົງ
").unwrap();
        let f = FormFile::parse(src).unwrap();
        set_language("");
        assert!(table(&f, Some(&form)).is_none(), "its own words");
        assert_eq!(next_language(Some(&form)), "en");
        set_language("en");
        let words = table(&f, Some(&form)).unwrap();
        assert_eq!(word_of(&words, "ok"), Some("OK"));
        assert_eq!(overflowing(&f, &words), [1], "the long English overflows its button, OK does not");
        assert!(language_note(&f, Some(&form)).contains("คำยาวเกินช่อง 1 ช่อง"), "{}", language_note(&f, Some(&form)));
        let rects: Vec<[i32; 4]> = f.control.iter().map(|c| c.bounds.unwrap()).collect();
        let pic = picture_in(&f, &rects, 1.0, None, None, "", Some(&words));
        let red = |x: i32, y: i32| {
            let c = pic.at(x, y);
            (c >> 16 & 0xff) > 200 && (c >> 8 & 0xff) < 80
        };
        assert!(red(150, 30) && red(209, 30), "a red frame round the button it overflows");
        assert!(!red(10, 30), "none round OK");
        assert_eq!(next_language(Some(&form)), "lo");
        set_language("lo");
        assert_eq!(next_language(Some(&form)), "", "after the last, its own words");
        assert!(language_note(&f, Some(&form)).contains("ยังไม่แปล 2 คำ"), "the title and wide: {}", language_note(&f, Some(&form)));
        set_language("");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A control's cursor shows at its bottom-right corner, drawn from the project's cursors in
    /// their own colours (phai-os's request 8); one without a cursor shows none.
    #[test]
    fn a_control_s_cursor_shows_in_the_designer() {
        let dir = std::env::temp_dir().join(format!("phai-view-cursors-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // a solid red square, its hotspot in its corner: easy to find among the glass
        std::fs::write(dir.join("pointer.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\">
<!-- hotspot 0 0 -->
<rect width=\"24\" height=\"24\" fill=\"#FF0000\"/>
</svg>
").unwrap();
        let src = "format = 1

[form]
name = \"C\"
title = \"\"
size = [300, 100]
platform = \"phai\"

[[control]]
kind = \"button\"
id = \"go\"
text = \"ไป\"
cursor = \"pointer\"
bounds = [10, 10, 100, 40]

[[control]]
kind = \"button\"
id = \"plain\"
text = \"เฉยๆ\"
bounds = [150, 10, 100, 40]
";
        let f = FormFile::parse(src).unwrap();
        let rects: Vec<[i32; 4]> = f.control.iter().map(|c| c.bounds.unwrap()).collect();
        let pic = picture_with(&f, &rects, 1.0, None, Some(&dir), None);
        let red = |x: i32, y: i32| {
            let c = pic.at(x, y);
            (c >> 16 & 0xff) > 200 && (c >> 8 & 0xff) < 60
        };
        assert!(red(110 - 12, 50 - 12), "the cursor at go's corner: {:08x}", pic.at(98, 38));
        assert!(!red(250 - 12, 50 - 12), "none at plain's");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
