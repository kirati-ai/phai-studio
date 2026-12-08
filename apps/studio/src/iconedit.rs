//! Project > Icons: the project's icons drawn and changed in Studio (phai-os's request 3: "วาดหรือแก้
//! ไอคอนใหม่ใน Studio โดยตัวตรวจของ phai-icon ผ่าน").
//!
//! - On the left, the project's icons (icons.rs: the folder its `.phj` names) by name and Thai
//!   name; New starts one.
//! - In the middle, the icon on its grid (24 units, or 16 for its 16 px file, the 24 one faint
//!   behind it as a guide), its margin marked. A tool draws on it with the mouse - a line, lines
//!   (each click a point; a click on the last point, a right-click or Enter ends them), a box, a
//!   circle - snapped to whole units (half units with Shift), each shape a line of the SVG.
//! - On the right, the SVG itself, to write by hand; under it the icon at 16, 24, 32 and 48 pixels
//!   on light and dark, and what phai-icon's checker says, by line.
//! - Save writes `name.svg` (or `16/name.svg`) and its Thai name in `names.txt` - only when the
//!   checker passes it. A change not saved is asked about before it is left.
//!
//! The SVG is the icon: the grid only adds lines to it, so what is drawn and what is written are
//! never two things.

use std::path::{Path, PathBuf};

use phai_icon::Icon;
use phai_ui::text::{t, tf};
use phai_ui::win;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi;
use windows::Win32::UI::Controls as cc;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;

const ID_LIST: i32 = 10;
const ID_NEW: i32 = 11;
const ID_NAME: i32 = 12;
const ID_THAI: i32 = 13;
const ID_SIZE: i32 = 14;
const ID_TOOL: i32 = 15;
const ID_TAKE: i32 = 16;
const ID_TEXT: i32 = 17;
const ID_CHECK: i32 = 18;
const ID_GRID: i32 = 19;
const ID_PREVIEW: i32 = 20;
const ID_SAVE: i32 = 21;
const ID_CLOSE: i32 = 2;
/// The timer that draws again a moment after typing stops.
const TIMER_REDRAW: usize = 1;

/// The shapes the mouse draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Line,
    Lines,
    Box,
    Circle,
}

impl Tool {
    pub const ALL: [Tool; 4] = [Tool::Line, Tool::Lines, Tool::Box, Tool::Circle];
    fn words(self) -> &'static str {
        match self {
            Tool::Line => t("Line (drag)"),
            Tool::Lines => t("Lines (click each point)"),
            Tool::Box => t("Box (drag)"),
            Tool::Circle => t("Circle (drag from its middle)"),
        }
    }
}

/// A new icon: the house style on `<svg>` (docs/icons.md 2: one colour, strokes 2 units wide,
/// round ends and corners), nothing drawn yet.
pub fn template(small: bool) -> String {
    let v = if small { 16 } else { 24 };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {v} {v}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n</svg>\n")
}

/// A number as SVG writes it: no `.0`, at most two places.
fn num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let s = format!("{r:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// `v` (grid units) on the grid: whole units, or halves; never off the grid (0 to `view`).
pub fn snap(v: f64, view: f64, halves: bool) -> f64 {
    let k = if halves { 2.0 } else { 1.0 };
    ((v * k).round() / k).clamp(0.0, view)
}

/// The element `tool` draws through `points` (grid units), one line of SVG; None when it would
/// draw nothing (a line of no length, a box without area, a circle of no size, fewer than two
/// points).
pub fn shape(tool: Tool, points: &[(f64, f64)]) -> Option<String> {
    let mut pts: Vec<(f64, f64)> = Vec::new();
    for p in points {
        if pts.last() != Some(p) {
            pts.push(*p);
        }
    }
    let (a, b) = (*pts.first()?, *pts.get(1)?);
    match tool {
        Tool::Line => Some(format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"/>", num(a.0), num(a.1), num(b.0), num(b.1))),
        Tool::Lines if pts.len() == 2 => shape(Tool::Line, &pts),
        Tool::Lines => Some(format!("<polyline points=\"{}\"/>", pts.iter().map(|(x, y)| format!("{} {}", num(*x), num(*y))).collect::<Vec<_>>().join(" "))),
        Tool::Box => {
            let (x, y, w, h) = (a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
            if w == 0.0 || h == 0.0 {
                return None;
            }
            // round corners, as the style asks, where the box is big enough for them
            let rx = if w >= 4.0 && h >= 4.0 { " rx=\"2\"" } else { "" };
            Some(format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{rx}/>", num(x), num(y), num(w), num(h)))
        }
        Tool::Circle => {
            let r = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
            let r = (r * 2.0).round() / 2.0;
            (r > 0.0).then(|| format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>", num(a.0), num(a.1), num(r)))
        }
    }
}

/// `text` with the shape `line` added last, just before `</svg>` (at the end when there is none).
pub fn add(text: &str, line: &str) -> String {
    match text.rfind("</svg>") {
        Some(at) => {
            let (head, tail) = text.split_at(at);
            let sep = if head.is_empty() || head.ends_with('\n') { "" } else { "\n" };
            format!("{head}{sep}{line}\n{tail}")
        }
        None => {
            let sep = if text.is_empty() || text.ends_with('\n') { "" } else { "\n" };
            format!("{text}{sep}{line}\n")
        }
    }
}

const SHAPES: [&str; 7] = ["<path", "<rect", "<circle", "<ellipse", "<line", "<polyline", "<polygon"];

/// `text` without its last shape that stands on a line of its own; None when it has none.
pub fn remove_last(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let k = lines.iter().rposition(|l| {
        let s = l.trim();
        SHAPES.iter().any(|p| s.strip_prefix(p).is_some_and(|rest| rest.starts_with([' ', '/', '>', '\t']))) && s.ends_with("/>")
    })?;
    Some(lines.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, l)| *l).collect())
}

/// Whether `name` can be an icon's: lowercase letters, digits and `-`, starting with a letter,
/// not ending in `-16` (that names the 16 px file) - the file's name on every system.
pub fn name_ok(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !name.ends_with('-')
        && !name.ends_with("-16")
        && !name.contains("--")
        && name.len() <= 60
}

/// The file of icon `name` in `folder`: `name.svg`, or `16/name.svg` for its 16 px drawing.
pub fn file_of(folder: &Path, name: &str, small: bool) -> PathBuf {
    if small { folder.join("16").join(format!("{name}.svg")) } else { folder.join(format!("{name}.svg")) }
}

/// What the file of `name` holds, its lines as Windows' boxes keep them; a new icon when there is
/// no file yet.
fn load_text(folder: &Path, name: &str, small: bool) -> String {
    std::fs::read_to_string(file_of(folder, name, small)).unwrap_or_else(|_| template(small))
}

/// Icon `name`'s Thai name in `names.txt` of `folder` set to `thai` (one line; its own name when
/// empty), the rest of the file as it was; added at the end when it has no line yet.
pub fn set_thai(folder: &Path, name: &str, thai: &str) -> std::io::Result<()> {
    let thai = thai.replace(['\r', '\n'], " ");
    let thai = thai.trim();
    let thai = if thai.is_empty() { name } else { thai };
    let path = folder.join("names.txt");
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut found = false;
    let mut out = String::new();
    for l in old.split_inclusive('\n') {
        let is_it = !l.trim_start().starts_with('#') && l.split_once('=').is_some_and(|(n, _)| n.trim() == name);
        if is_it && !found {
            found = true;
            out.push_str(&format!("{name} = {thai}\n"));
        } else if !is_it {
            out.push_str(l);
        }
    }
    if !found {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{name} = {thai}\n"));
    }
    if out != old {
        std::fs::write(&path, out)?;
    }
    Ok(())
}

/// Icon `name` written into `folder` - `text` checked by phai-icon first, its view box the size
/// asked for - and its Thai name. The file written, or why not, by line.
pub fn save(folder: &Path, name: &str, thai: &str, small: bool, text: &str) -> Result<PathBuf, String> {
    if !name_ok(name) {
        return Err(tf("{0}: an icon's name is lowercase letters, digits and -, like folder-open", &[&name]));
    }
    let text = text.replace("\r\n", "\n");
    let icon = phai_icon::read(&text, phai_icon::Kind::Icon).map_err(|ps| ps.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("\n"))?;
    let want = if small { 16.0 } else { 24.0 };
    if icon.view != [0.0, 0.0, want, want] {
        return Err(tf("The {0} px drawing's view box is 0 0 {0} {0}", &[&want]));
    }
    let path = file_of(folder, name, small);
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    std::fs::write(&path, &text).map_err(fail)?;
    set_thai(folder, name, thai).map_err(|e| format!("names.txt: {e}"))?;
    crate::icons::forget();
    Ok(path)
}

/// The colours a picture is drawn in: R G B.
type Rgb = (u8, u8, u8);

/// Where the grid lies in a window `w` x `h`: its left, top and one unit's pixels.
fn grid_place(w: i32, h: i32, view: f64) -> (f64, f64, f64) {
    let side = (w.min(h) - 16).max(16) as f64;
    let unit = (side / view).floor().max(1.0);
    let used = unit * view;
    (((w as f64 - used) / 2.0).floor(), ((h as f64 - used) / 2.0).floor(), unit)
}

/// One colour over a pixel by `a` (0 to 255) of it: B G R in `px`.
fn blend(px: &mut [u8], c: Rgb, a: u32) {
    let mix = |under: u8, over: u8| ((under as u32 * (255 - a) + over as u32 * a) / 255) as u8;
    px[0] = mix(px[0], c.2);
    px[1] = mix(px[1], c.1);
    px[2] = mix(px[2], c.0);
}

/// `icon` drawn `side` pixels square at (`x`, `y`) of the B G R A picture `pic` (`w` wide), in
/// `c`, its coverage times `strength` (0 to 255).
fn put(pic: &mut [u8], w: i32, h: i32, icon: &Icon, x: i32, y: i32, side: i32, c: Rgb, strength: u32) {
    if side <= 0 {
        return;
    }
    let img = phai_icon::draw::draw(icon, side as usize, side as usize, (255, 255, 255));
    for j in 0..side {
        for i in 0..side {
            let (px, py) = (x + i, y + j);
            if px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            let a = img.alpha(i as usize, j as usize) as u32 * strength / 255;
            if a > 0 {
                let k = ((py * w + px) * 4) as usize;
                blend(&mut pic[k..k + 4], c, a);
            }
        }
    }
}

/// The grid's picture, `w` x `h` B G R A: the background, a line each unit (stronger at the
/// margin the style keeps), `ghost` faint, the icon, and the shape being drawn in the accent.
#[allow(clippy::too_many_arguments)]
fn grid_picture(w: i32, h: i32, view: f64, ghost: Option<&Icon>, icon: Option<&Icon>, drawing: Option<&Icon>, colours: [Rgb; 4]) -> Vec<u8> {
    let [bg, fg, rule, accent] = colours;
    let mut pic = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
    for p in pic.chunks_mut(4) {
        p.copy_from_slice(&[bg.2, bg.1, bg.0, 255]);
    }
    let (ox, oy, unit) = grid_place(w, h, view);
    let n = view as i32;
    let margin = if view <= 16.0 { 1 } else { 2 };
    for k in 0..=n {
        let strength = if k == 0 || k == n { 160 } else if k == margin || k == n - margin { 120 } else { 55 };
        let at = |o: f64| (o + k as f64 * unit) as i32;
        let (x, y) = (at(ox).min(w - 1), at(oy).min(h - 1));
        for j in oy as i32..=(oy + unit * view) as i32 {
            for (px, py) in [(x, j), (j - oy as i32 + ox as i32, y)] {
                if px >= 0 && py >= 0 && px < w && py < h {
                    let k = ((py * w + px) * 4) as usize;
                    blend(&mut pic[k..k + 4], rule, strength);
                }
            }
        }
    }
    let side = (unit * view) as i32;
    if let Some(g) = ghost {
        put(&mut pic, w, h, g, ox as i32, oy as i32, side, fg, 50);
    }
    if let Some(i) = icon {
        put(&mut pic, w, h, i, ox as i32, oy as i32, side, fg, 255);
    }
    if let Some(d) = drawing {
        put(&mut pic, w, h, d, ox as i32, oy as i32, side, accent, 230);
    }
    pic
}

/// The icon at each size the eye will meet it - 16, 24, 32, 48, times the screen's `scale` - on
/// light and on dark, side by side: the picture, `w` x `h` B G R A.
fn preview_picture(w: i32, h: i32, icon: Option<&Icon>, bg: Rgb, scale: f64) -> Vec<u8> {
    let mut pic = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
    for p in pic.chunks_mut(4) {
        p.copy_from_slice(&[bg.2, bg.1, bg.0, 255]);
    }
    let Some(icon) = icon else { return pic };
    let half = h / 2;
    for (row, (ground, ink)) in [((250u8, 250u8, 250u8), (28u8, 36u8, 32u8)), ((24, 30, 27), (236, 244, 240))].into_iter().enumerate() {
        let top = row as i32 * half;
        for y in top..(top + half).min(h) {
            for x in 0..w {
                let k = ((y * w + x) * 4) as usize;
                pic[k..k + 4].copy_from_slice(&[ground.2, ground.1, ground.0, 255]);
            }
        }
        let mut x = (8.0 * scale) as i32;
        for side in [16, 24, 32, 48] {
            let side = ((side as f64 * scale).round() as i32).min(half);
            put(&mut pic, w, h, icon, x, top + (half - side) / 2, side, ink, 255);
            x += side + (14.0 * scale) as i32;
        }
    }
    pic
}

/// A B G R A picture shown at (0, 0) of `dc`.
fn show(dc: Gdi::HDC, pic: &[u8], w: i32, h: i32) {
    if w <= 0 || h <= 0 || pic.len() < (w * h * 4) as usize {
        return;
    }
    let info = Gdi::BITMAPINFO {
        bmiHeader: Gdi::BITMAPINFOHEADER { biSize: std::mem::size_of::<Gdi::BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: Gdi::BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    unsafe {
        Gdi::SetDIBitsToDevice(dc, 0, 0, w as u32, h as u32, 0, 0, 0, h as u32, pic.as_ptr() as *const _, &info, Gdi::DIB_RGB_COLORS);
    }
}

fn rgb(c: phai_ui::theme::Color) -> Rgb {
    (c.r, c.g, c.b)
}

struct Editor {
    folder: PathBuf,
    /// The icon being drawn: its name as saved ("" until a new one is saved), and which drawing.
    name: String,
    small: bool,
    /// The SVG as it was loaded or saved: what is typed after it is a change.
    saved_text: String,
    saved_thai: String,
    tool: Tool,
    /// The shape being drawn: its points so far (grid units), and where the mouse is.
    points: Vec<(f64, f64)>,
    hover: Option<(f64, f64)>,
    dragging: bool,
    /// The text read by phai-icon: the icon, or its problems; and the 24 drawing behind a 16 one.
    icon: Option<Icon>,
    ghost: Option<Icon>,
    list: HWND,
    names: Vec<(String, String)>,
    boxes: [HWND; 5],
    text: HWND,
    check: HWND,
    grid: HWND,
    preview: HWND,
    labels: Vec<HWND>,
    buttons: Vec<(i32, HWND)>,
    loading: bool,
    done: bool,
    saved_any: bool,
}

fn state<'a>(h: HWND) -> Option<&'a mut Editor> {
    unsafe { win::state::<Editor>(h) }
}

/// The editor of the window `h` or of its parent (the grid and the preview are its children).
fn editor_of<'a>(h: HWND) -> Option<(HWND, &'a mut Editor)> {
    let parent = unsafe { wm::GetParent(h) }.unwrap_or_default();
    state(parent).map(|e| (parent, e))
}

/// Opens the icons of the project's icon folder `folder` to draw and change, with `first` chosen
/// (`name-16`: its 16 px drawing), else the first one; true when one was saved.
pub fn open(owner: HWND, folder: &Path, first: Option<&str>) -> bool {
    win::init();
    let class = win::register("PhaiIconEditor", Some(proc_), None);
    let pane = win::register("PhaiIconPane", Some(pane_proc), None);
    let title = win::wide(t("Icons"));
    unsafe {
        let hwnd = wm::CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU | wm::WS_THICKFRAME | wm::WS_MAXIMIZEBOX | wm::WS_CLIPCHILDREN, 0, 0, 100, 100, Some(owner), None, Some(win::instance()), None).unwrap_or_default();
        let font = win::font(hwnd, 0, false);
        let list = win::list(hwnd, ID_LIST, font, &[(t("Name"), 120), (t("Thai name"), 130)]);
        let mut labels = Vec::new();
        for w in [t("Name"), t("Thai name"), t("Drawing"), t("Draw")] {
            labels.push(win::label(hwnd, w, 0, font));
        }
        let name = win::edit(hwnd, "", ID_NAME, font, false);
        let thai = win::edit(hwnd, "", ID_THAI, font, false);
        let size = win::combo(hwnd, ID_SIZE, font, &[t("24 px (name.svg)"), t("16 px (16/name.svg)")]);
        let tools: Vec<&str> = Tool::ALL.iter().map(|t| t.words()).collect();
        let tool = win::combo(hwnd, ID_TOOL, font, &tools);
        let take = win::button(hwnd, t("Take Out the Last Shape"), ID_TAKE, font, false);
        let text = win::edit_lines(hwnd, "", ID_TEXT, font);
        let check = win::edit_lines(hwnd, "", ID_CHECK, font);
        wm::SendMessageW(check, 0x00CF /* EM_SETREADONLY */, Some(WPARAM(1)), None);
        let child = |id: i32| wm::CreateWindowExW(Default::default(), PCWSTR(pane.as_ptr()), PCWSTR::null(), wm::WS_CHILD | wm::WS_VISIBLE | wm::WS_TABSTOP, 0, 0, 10, 10, Some(hwnd), Some(wm::HMENU(id as isize as *mut _)), Some(win::instance()), None).unwrap_or_default();
        let (grid, preview) = (child(ID_GRID), child(ID_PREVIEW));
        let mut buttons = Vec::new();
        for (id, w) in [(ID_NEW, t("New Icon")), (ID_SAVE, t("Save")), (ID_CLOSE, t("Close"))] {
            buttons.push((id, win::button(hwnd, w, id, font, id == ID_SAVE)));
        }
        buttons.push((ID_TAKE, take));
        win::set_state(
            hwnd,
            Box::new(Editor {
                folder: folder.to_path_buf(),
                name: String::new(),
                small: false,
                saved_text: String::new(),
                saved_thai: String::new(),
                tool: Tool::Line,
                points: Vec::new(),
                hover: None,
                dragging: false,
                icon: None,
                ghost: None,
                list,
                names: Vec::new(),
                boxes: [name, thai, size, tool, take],
                text,
                check,
                grid,
                preview,
                labels,
                buttons,
                loading: false,
                done: false,
                saved_any: false,
            }),
        );
        fill_list(hwnd);
        let start = first.map(str::to_string).or_else(|| state(hwnd).and_then(|e| e.names.first().map(|(n, _)| n.clone())));
        match start {
            Some(n) => match n.strip_suffix("-16") {
                Some(stem) => load(hwnd, stem, true),
                None => load(hwnd, &n, false),
            },
            None => start_new(hwnd),
        }
        let (w, h) = (win::px(hwnd, 1060), win::px(hwnd, 680));
        let _ = wm::SetWindowPos(hwnd, None, 0, 0, w, h, wm::SWP_NOZORDER | wm::SWP_NOMOVE);
        win::center_on(hwnd, owner);
        layout(hwnd);
        win::theme_frame(hwnd);
        win::enable(owner, false);
        win::show_top(hwnd);
        let mut msg = wm::MSG::default();
        // PHAI_ICONS_SHOT: a picture of the editor (its layout checked), then the end.
        if let Ok(out) = std::env::var("PHAI_ICONS_SHOT") {
            for _ in 0..20 {
                while wm::PeekMessageW(&mut msg, None, 0, 0, wm::PM_REMOVE).as_bool() {
                    let _ = wm::TranslateMessage(&msg);
                    wm::DispatchMessageW(&msg);
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            if let Err(e) = phai_ui::shot::save(hwnd, Path::new(&out)) {
                eprintln!("PHAI_ICONS_SHOT: {e}");
            }
            if let Some(e) = state(hwnd) {
                e.done = true;
            }
        }
        while state(hwnd).is_some_and(|e| !e.done) {
            if !wm::GetMessageW(&mut msg, None, 0, 0).as_bool() {
                wm::PostQuitMessage(msg.wParam.0 as i32);
                break;
            }
            // Enter in the grid ends the lines being drawn; elsewhere the dialog's keys
            if msg.message == wm::WM_KEYDOWN && msg.hwnd == state(hwnd).map(|e| e.grid).unwrap_or_default() {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
                continue;
            }
            if !wm::IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
        }
        let saved = state(hwnd).is_some_and(|e| e.saved_any);
        win::enable(owner, true);
        let _ = wm::SetForegroundWindow(owner);
        let _ = wm::DestroyWindow(hwnd);
        saved
    }
}

fn fill_list(h: HWND) {
    let Some(e) = state(h) else { return };
    e.loading = true;
    // every icon: its 24 px file, or (drawn only small so far) its 16 px one
    let mut names: Vec<String> = crate::icons::list(&e.folder).into_iter().map(|(n, _)| n).collect();
    for (n, _) in crate::icons::list(&e.folder.join("16")) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    names.sort();
    e.names = names.into_iter().map(|n| {
        let thai = thai_name(&e.folder, &n);
        (n, thai)
    }).collect();
    unsafe {
        wm::SendMessageW(e.list, cc::LVM_DELETEALLITEMS, None, None);
    }
    for (n, thai) in &e.names {
        win::list_add(e.list, &[n, thai]);
    }
    if let Some(i) = e.names.iter().position(|(n, _)| *n == e.name) {
        win::list_select(e.list, i);
    }
    e.loading = false;
}

/// Icon `name`'s Thai name as `names.txt` has it; empty when it has none of its own.
fn thai_name(folder: &Path, name: &str) -> String {
    std::fs::read_to_string(folder.join("names.txt"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .find(|(n, _)| n.trim() == name)
        .map(|(_, t)| t.trim().to_string())
        .filter(|t| t != name)
        .unwrap_or_default()
}

fn crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

fn text_now(e: &Editor) -> String {
    win::text_of(e.text).replace("\r\n", "\n")
}

/// Whether what is in the boxes is not what was loaded or saved.
fn changed(e: &Editor) -> bool {
    text_now(e) != e.saved_text || win::text_of(e.boxes[1]).trim() != e.saved_thai || (e.name.is_empty() && !win::text_of(e.boxes[0]).trim().is_empty())
}

/// A change not saved: asked about first. False when the person would rather stay.
fn may_leave(h: HWND) -> bool {
    let Some(e) = state(h) else { return true };
    if !changed(e) {
        return true;
    }
    let shown = if e.name.is_empty() { t("The new icon").to_string() } else { e.name.clone() };
    match win::message(Some(h), &tf("Save the changes to {0}?", &[&shown]), t("Icons"), wm::MB_YESNOCANCEL | wm::MB_ICONQUESTION) {
        wm::IDYES => save_now(h),
        wm::IDNO => true,
        _ => false,
    }
}

/// Drawing `small` of icon `name` into the boxes.
fn load(h: HWND, name: &str, small: bool) {
    let Some(e) = state(h) else { return };
    e.loading = true;
    e.name = name.to_string();
    e.small = small;
    let text = load_text(&e.folder, name, small);
    e.saved_text = text.replace("\r\n", "\n");
    e.saved_thai = thai_name(&e.folder, name);
    win::set_text(e.boxes[0], name);
    win::set_text(e.boxes[1], &e.saved_thai);
    unsafe {
        wm::SendMessageW(e.boxes[2], 0x014E /* CB_SETCURSEL */, Some(WPARAM(small as usize)), None);
    }
    win::set_text(e.text, &crlf(&text));
    e.points.clear();
    if let Some(i) = e.names.iter().position(|(n, _)| n == name) {
        win::list_select(e.list, i);
    }
    e.loading = false;
    read_now(h);
}

/// A new icon, not named yet.
fn start_new(h: HWND) {
    let Some(e) = state(h) else { return };
    e.loading = true;
    e.name.clear();
    e.small = false;
    e.saved_text = template(false);
    e.saved_thai.clear();
    win::set_text(e.boxes[0], "");
    win::set_text(e.boxes[1], "");
    unsafe {
        wm::SendMessageW(e.boxes[2], 0x014E, Some(WPARAM(0)), None);
        wm::SendMessageW(e.list, cc::LVM_SETITEMSTATE, Some(WPARAM(usize::MAX)), Some(LPARAM(&cc::LVITEMW { stateMask: cc::LVIS_SELECTED, ..Default::default() } as *const _ as isize)));
        let _ = km::SetFocus(Some(e.boxes[0]));
    }
    win::set_text(e.text, &crlf(&template(false)));
    e.points.clear();
    e.loading = false;
    read_now(h);
}

/// The text read again by phai-icon: the icon drawn, or what is wrong by line.
fn read_now(h: HWND) {
    let Some(e) = state(h) else { return };
    let text = text_now(e);
    let words = match phai_icon::read(&text, phai_icon::Kind::Icon) {
        Ok(i) => {
            let want = if e.small { 16.0 } else { 24.0 };
            let size_ok = i.view == [0.0, 0.0, want, want];
            e.icon = Some(i);
            if size_ok {
                t("phai-icon's checker passes it.").to_string()
            } else {
                tf("The {0} px drawing's view box is 0 0 {0} {0}", &[&want])
            }
        }
        Err(ps) => {
            e.icon = None;
            let mut s = t("phai-icon's checker refuses it:").to_string();
            for p in ps {
                s.push_str("\r\n");
                s.push_str(&p.to_string());
            }
            s
        }
    };
    win::set_text(e.check, &words);
    // the 24 drawing faint behind the 16 one, to draw it after
    e.ghost = if e.small && !e.name.is_empty() {
        std::fs::read_to_string(file_of(&e.folder, &e.name, false)).ok().and_then(|t| phai_icon::read(&t, phai_icon::Kind::Icon).ok())
    } else {
        None
    };
    redraw(e);
}

fn redraw(e: &Editor) {
    for w in [e.grid, e.preview] {
        unsafe {
            let _ = Gdi::InvalidateRect(Some(w), None, false);
        }
    }
}

/// Saves what is in the boxes; true when it was saved.
fn save_now(h: HWND) -> bool {
    let Some(e) = state(h) else { return false };
    let name = win::text_of(e.boxes[0]).trim().to_string();
    let thai = win::text_of(e.boxes[1]).trim().to_string();
    let text = text_now(e);
    // a new one, or one renamed, over an icon that is there already: asked first
    let target = file_of(&e.folder, &name, e.small);
    if name != e.name && name_ok(&name) && target.is_file() && win::message(Some(h), &tf("{0} is an icon already. Draw over it?", &[&name]), t("Icons"), wm::MB_YESNO | wm::MB_ICONQUESTION) != wm::IDYES {
        return false;
    }
    match save(&e.folder, &name, &thai, e.small, &text) {
        Ok(_) => {
            e.name = name;
            e.saved_text = text;
            e.saved_thai = thai;
            e.saved_any = true;
            fill_list(h);
            read_now(h);
            true
        }
        Err(why) => {
            win::message(Some(h), &tf("Not saved:\n{0}", &[&why]), t("Icons"), wm::MB_ICONWARNING);
            false
        }
    }
}

/// The shape being drawn added to the text, the mouse's last point with it.
fn finish_shape(h: HWND) {
    let Some(e) = state(h) else { return };
    let pts = std::mem::take(&mut e.points);
    e.dragging = false;
    if let Some(line) = shape(e.tool, &pts) {
        let text = add(&text_now(e), &line);
        win::set_text(e.text, &crlf(&text));
        read_now(h);
    } else {
        redraw(e);
    }
}

fn command(h: HWND, id: i32, code: u32) {
    let Some(e) = state(h) else { return };
    if e.loading {
        return;
    }
    match id {
        ID_CLOSE => {
            if may_leave(h) {
                if let Some(e) = state(h) {
                    e.done = true;
                }
            }
        }
        ID_SAVE => {
            save_now(h);
        }
        ID_NEW => {
            if may_leave(h) {
                start_new(h);
            }
        }
        ID_TAKE => {
            if let Some(text) = remove_last(&text_now(e)) {
                win::set_text(e.text, &crlf(&text));
                read_now(h);
            }
        }
        ID_TEXT if code == 0x0300 /* EN_CHANGE */ => unsafe {
            // drawn again once typing pauses, not at every key
            wm::SetTimer(Some(h), TIMER_REDRAW, 150, None);
        },
        ID_TOOL if code == 1 /* CBN_SELCHANGE */ => {
            let i = win::combo_selected(e.boxes[3]);
            e.tool = Tool::ALL.get(i.max(0) as usize).copied().unwrap_or(Tool::Line);
            e.points.clear();
            redraw(e);
        }
        ID_SIZE if code == 1 => {
            let small = win::combo_selected(e.boxes[2]) == 1;
            if small == e.small {
                return;
            }
            if !may_leave(h) {
                if let Some(e) = state(h) {
                    unsafe {
                        wm::SendMessageW(e.boxes[2], 0x014E, Some(WPARAM(e.small as usize)), None);
                    }
                }
                return;
            }
            let Some(e) = state(h) else { return };
            if e.name.is_empty() {
                // a new icon: only its starting text changes
                e.small = small;
                e.saved_text = template(small);
                win::set_text(e.text, &crlf(&template(small)));
                read_now(h);
            } else {
                let name = e.name.clone();
                load(h, &name, small);
            }
        }
        _ => {}
    }
}

fn layout(h: HWND) {
    let Some(e) = state(h) else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(h, &mut r);
    }
    let px = |v| win::px(h, v);
    let (m, row, gap) = (px(12), px(24), px(6));
    let button = |id: i32| e.buttons.iter().find(|(i, _)| *i == id).map(|(_, b)| *b).unwrap_or_default();
    let by = r.bottom - m - row;
    // the list
    let list_w = px(260).min((r.right - 2 * m) / 4).max(px(150));
    win::move_to(e.list, m, m, list_w, by - gap - m);
    win::move_to(button(ID_NEW), m, by, list_w, row);
    // the fields above the grid
    let x = m + list_w + px(14);
    let right_w = px(380).min((r.right - x - m) / 2).max(px(220));
    let mid_w = r.right - m - right_w - px(14) - x;
    let label_w = px(84);
    let mut y = m;
    for (k, b) in e.boxes.iter().take(4).enumerate() {
        win::move_to(e.labels[k], x, y + px(3), label_w, row);
        let combo = k >= 2;
        let full = mid_w - label_w - gap;
        // the tool and, beside it, the button that takes the last shape out: as wide as its words
        // (Thai or English), the tool the rest
        let take_w = {
            let font = Gdi::HFONT(unsafe { wm::SendMessageW(e.boxes[4], wm::WM_GETFONT, None, None) }.0 as *mut _);
            (win::measure(e.boxes[4], font, &win::text_of(e.boxes[4])).0 + px(32)).min(full * 3 / 5)
        };
        let w = if k == 3 { full - gap - take_w } else { full };
        win::move_to(*b, x + label_w + gap, y, w, if combo { px(200) } else { row });
        if k == 3 {
            win::move_to(e.boxes[4], x + label_w + gap + w + gap, y, full - w - gap, row);
        }
        y += row + gap;
    }
    win::move_to(e.grid, x, y, mid_w, by - gap - y);
    // the text, the sizes, what the checker says
    let rx = r.right - m - right_w;
    let preview_h = px(124);
    let check_h = px(110);
    let text_h = (by - gap - m - preview_h - check_h - 2 * gap).max(px(80));
    win::move_to(e.text, rx, m, right_w, text_h);
    win::move_to(e.preview, rx, m + text_h + gap, right_w, preview_h);
    win::move_to(e.check, rx, m + text_h + gap + preview_h + gap, right_w, check_h);
    win::move_to(button(ID_CLOSE), r.right - m - px(90), by, px(90), row);
    win::move_to(button(ID_SAVE), r.right - m - px(90) * 2 - gap, by, px(90), row);
}

fn colours() -> [Rgb; 4] {
    let bg = win::window_background();
    let fg = win::window_text();
    let accent = phai_ui::theme::current().var_color("--accent").unwrap_or(phai_ui::theme::Color::rgb(0x12, 0x85, 0x5f));
    [rgb(bg), rgb(fg), rgb(fg), rgb(accent)]
}

/// The mouse at (`mx`, `my`) of the grid window, in grid units; None off the grid.
fn at_units(g: HWND, e: &Editor, mx: i32, my: i32, halves: bool) -> Option<(f64, f64)> {
    let mut r = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(g, &mut r);
    }
    let view = if e.small { 16.0 } else { 24.0 };
    let (ox, oy, unit) = grid_place(r.right, r.bottom, view);
    let (u, v) = ((mx as f64 - ox) / unit, (my as f64 - oy) / unit);
    // a little outside the grid still lands on its edge
    if u < -0.75 || v < -0.75 || u > view + 0.75 || v > view + 0.75 {
        return None;
    }
    Some((snap(u, view, halves), snap(v, view, halves)))
}

/// The icon with the shape being drawn, to show it as the mouse moves.
fn drawing(e: &Editor) -> Option<Icon> {
    let mut pts = e.points.clone();
    if let Some(p) = e.hover {
        if !pts.is_empty() {
            pts.push(p);
        }
    }
    let line = shape(e.tool, &pts)?;
    phai_icon::read(&add(&template(e.small), &line), phai_icon::Kind::Icon).ok()
}

extern "system" fn pane_proc(g: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some((h, e)) = editor_of(g) else { return win::def(g, msg, w, l) };
    let is_grid = g == e.grid;
    let (mx, my) = ((l.0 & 0xFFFF) as i16 as i32, ((l.0 >> 16) & 0xFFFF) as i16 as i32);
    let shift = (w.0 & 0x0004) != 0; // MK_SHIFT
    match msg {
        wm::WM_PAINT => {
            let mut ps = Gdi::PAINTSTRUCT::default();
            let dc = unsafe { Gdi::BeginPaint(g, &mut ps) };
            let mut r = RECT::default();
            unsafe {
                let _ = wm::GetClientRect(g, &mut r);
            }
            let pic = if is_grid {
                let view = if e.small { 16.0 } else { 24.0 };
                let now = drawing(e);
                grid_picture(r.right, r.bottom, view, e.ghost.as_ref(), e.icon.as_ref(), now.as_ref(), colours())
            } else {
                preview_picture(r.right, r.bottom, e.icon.as_ref(), colours()[0], win::px(g, 100) as f64 / 100.0)
            };
            show(dc, &pic, r.right, r.bottom);
            unsafe {
                let _ = Gdi::EndPaint(g, &ps);
            }
            LRESULT(0)
        }
        wm::WM_ERASEBKGND => LRESULT(1),
        wm::WM_LBUTTONDOWN if is_grid => {
            unsafe {
                let _ = km::SetFocus(Some(g));
            }
            let Some(p) = at_units(g, e, mx, my, shift) else { return LRESULT(0) };
            match e.tool {
                Tool::Lines => {
                    // a click on the last point ends the lines
                    if e.points.last() == Some(&p) && e.points.len() >= 2 {
                        finish_shape(h);
                    } else {
                        e.points.push(p);
                        redraw(e);
                    }
                }
                _ => {
                    e.points = vec![p];
                    e.dragging = true;
                    unsafe {
                        km::SetCapture(g);
                    }
                }
            }
            LRESULT(0)
        }
        wm::WM_MOUSEMOVE if is_grid => {
            let p = at_units(g, e, mx, my, shift).or(if e.dragging { e.hover } else { None });
            if p != e.hover {
                e.hover = p;
                if !e.points.is_empty() {
                    redraw(e);
                }
            }
            LRESULT(0)
        }
        wm::WM_LBUTTONUP if is_grid && e.dragging => {
            // the drag ends before the mouse is let go: letting it go sends WM_CAPTURECHANGED at
            // once, which would otherwise throw the shape away
            e.dragging = false;
            if let Some(p) = at_units(g, e, mx, my, shift).or(e.hover) {
                e.points.push(p);
            }
            unsafe {
                let _ = km::ReleaseCapture();
            }
            finish_shape(h);
            LRESULT(0)
        }
        wm::WM_RBUTTONUP if is_grid => {
            if e.tool == Tool::Lines && e.points.len() >= 2 {
                finish_shape(h);
            }
            LRESULT(0)
        }
        wm::WM_KEYDOWN if is_grid => {
            match w.0 as u16 {
                k if k == km::VK_RETURN.0 && e.tool == Tool::Lines => finish_shape(h),
                k if k == km::VK_ESCAPE.0 => {
                    let was = std::mem::replace(&mut e.dragging, false);
                    e.points.clear();
                    if was {
                        unsafe {
                            let _ = km::ReleaseCapture();
                        }
                    }
                    redraw(e);
                }
                k if k == km::VK_TAB.0 => unsafe {
                    let back = km::GetKeyState(km::VK_SHIFT.0 as i32) < 0;
                    if let Ok(next) = wm::GetNextDlgTabItem(h, Some(g), back) {
                        let _ = km::SetFocus(Some(next));
                    }
                },
                _ => {}
            }
            LRESULT(0)
        }
        wm::WM_CAPTURECHANGED if is_grid && e.dragging => {
            // the mouse taken away mid-drag (a window in front, Alt+Tab): nothing half drawn stays
            e.dragging = false;
            e.points.clear();
            redraw(e);
            LRESULT(0)
        }
        wm::WM_GETDLGCODE if is_grid => LRESULT(0x0004 /* DLGC_WANTALLKEYS */),
        _ => win::def(g, msg, w, l),
    }
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(e) = state(h) else { return win::def(h, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            layout(h);
            redraw(e);
            LRESULT(0)
        }
        wm::WM_TIMER if w.0 == TIMER_REDRAW => {
            unsafe {
                let _ = wm::KillTimer(Some(h), TIMER_REDRAW);
            }
            read_now(h);
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            if hdr.hwndFrom == e.list && hdr.code == cc::LVN_ITEMCHANGED && !e.loading {
                let nm = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if nm.uNewState & cc::LVIS_SELECTED.0 != 0 && nm.uOldState & cc::LVIS_SELECTED.0 == 0 {
                    let Some(n) = e.names.get(nm.iItem as usize).map(|(n, _)| n.clone()) else { return LRESULT(0) };
                    if n != e.name {
                        if may_leave(h) {
                            // its 24 px drawing first, unless it has only a 16 px one
                            let small = state(h).is_some_and(|e| !file_of(&e.folder, &n, false).is_file() && file_of(&e.folder, &n, true).is_file());
                            load(h, &n, small);
                        } else if let Some(e) = state(h) {
                            e.loading = true;
                            if let Some(i) = e.names.iter().position(|(m, _)| *m == e.name) {
                                win::list_select(e.list, i);
                            }
                            e.loading = false;
                        }
                    }
                }
                return LRESULT(0);
            }
            win::def(h, msg, w, l)
        }
        wm::WM_COMMAND => {
            command(h, win::loword(w.0) as i32, win::hiword(w.0) as u32);
            LRESULT(0)
        }
        wm::WM_CLOSE => {
            if may_leave(h) {
                if let Some(e) = state(h) {
                    e.done = true;
                }
            }
            LRESULT(0)
        }
        _ => win::def(h, msg, w, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(text: &str) -> Icon {
        phai_icon::read(text, phai_icon::Kind::Icon).unwrap_or_else(|p| panic!("{p:?}\n{text}"))
    }

    /// Each tool's shape is one line of SVG that phai-icon's checker passes, on the 24 and the
    /// 16 grid; what draws nothing adds nothing; the last shape comes out again.
    #[test]
    fn every_tool_draws_what_the_checker_passes() {
        for small in [false, true] {
            let mut text = template(small);
            let empty = checked(&text);
            assert_eq!(empty.view[2], if small { 16.0 } else { 24.0 });
            assert!(empty.shapes.is_empty());
            let shapes = [
                (Tool::Line, vec![(2.0, 2.0), (12.0, 12.0)]),
                (Tool::Lines, vec![(2.0, 12.0), (2.0, 12.0), (6.0, 4.0), (10.0, 12.0)]),
                (Tool::Box, vec![(10.0, 3.0), (3.0, 9.5)]),
                (Tool::Circle, vec![(8.0, 8.0), (11.0, 12.0)]),
            ];
            for (tool, pts) in &shapes {
                let line = shape(*tool, pts).unwrap_or_else(|| panic!("{tool:?}"));
                text = add(&text, &line);
                let icon = checked(&text);
                assert!(!icon.shapes.is_empty());
            }
            assert!(text.contains("<line x1=\"2\" y1=\"2\" x2=\"12\" y2=\"12\"/>"), "{text}");
            assert!(text.contains("<polyline points=\"2 12 6 4 10 12\"/>"), "repeated points dropped: {text}");
            assert!(text.contains("<rect x=\"3\" y=\"3\" width=\"7\" height=\"6.5\" rx=\"2\"/>"), "{text}");
            assert!(text.contains("<circle cx=\"8\" cy=\"8\" r=\"5\"/>"), "{text}");
            assert!(text.trim_end().ends_with("</svg>"), "shapes go inside <svg>: {text}");
            // the image has ink where the line runs
            let img = phai_icon::draw::draw(&checked(&text), 48, 48, (0, 0, 0));
            assert!(img.rgba.chunks(4).filter(|p| p[3] > 128).count() > 100);
            // nothing for a line of no length, a flat box, a circle of no size, one point
            assert_eq!(shape(Tool::Line, &[(3.0, 3.0), (3.0, 3.0)]), None);
            assert_eq!(shape(Tool::Box, &[(3.0, 3.0), (9.0, 3.0)]), None);
            assert_eq!(shape(Tool::Circle, &[(3.0, 3.0), (3.1, 3.0)]), None);
            assert_eq!(shape(Tool::Lines, &[(3.0, 3.0)]), None);
            // a small box keeps square corners
            assert_eq!(shape(Tool::Box, &[(1.0, 1.0), (3.0, 3.0)]).as_deref(), Some("<rect x=\"1\" y=\"1\" width=\"2\" height=\"2\"/>"));
            // taken out from the last
            let fewer = remove_last(&text).unwrap();
            assert!(!fewer.contains("<circle") && fewer.contains("<rect"), "{fewer}");
            checked(&fewer);
            let mut t = text.clone();
            for _ in 0..4 {
                t = remove_last(&t).unwrap();
            }
            assert_eq!(t, template(small), "back to where it started");
            assert_eq!(remove_last(&t), None, "nothing left to take out");
        }
    }

    /// Snapping: whole units, halves with Shift, never off the grid; numbers written short.
    #[test]
    fn the_grid_snaps_and_numbers_are_short() {
        assert_eq!(snap(3.4, 24.0, false), 3.0);
        assert_eq!(snap(3.6, 24.0, false), 4.0);
        assert_eq!(snap(3.3, 16.0, true), 3.5);
        assert_eq!(snap(-2.0, 24.0, false), 0.0);
        assert_eq!(snap(30.0, 16.0, false), 16.0);
        assert_eq!(num(2.0), "2");
        assert_eq!(num(2.5), "2.5");
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(1.0 / 3.0), "0.33");
        // shapes added to a text with no </svg>, or one ending without a new line
        assert_eq!(add("<svg>", "<line/>"), "<svg>\n<line/>\n");
        assert_eq!(add("<svg></svg>", "<line/>"), "<svg>\n<line/>\n</svg>");
    }

    #[test]
    fn icon_names() {
        for good in ["folder", "folder-open", "a1", "battery-low"] {
            assert!(name_ok(good), "{good}");
        }
        for bad in ["", "Folder", "1st", "folder-16", "ไผ่", "a b", "a_b", "a-", "a--b", "-a"] {
            assert!(!name_ok(bad), "{bad}");
        }
    }

    /// Save: checked first (refused by line, nothing written); the size's file and view box; the
    /// Thai name set in names.txt with its other lines kept; a 16 px drawing in 16/.
    #[test]
    fn an_icon_is_saved_only_when_the_checker_passes() {
        let root = std::env::temp_dir().join(format!("phai-iconedit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("assets/icons");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("names.txt"), "# Thai names\nok = ปกติ\nring = ring\n").unwrap();
        let ring = add(&template(false), &shape(Tool::Circle, &[(12.0, 12.0), (12.0, 4.0)]).unwrap());
        // outside the subset: refused, by line, nothing written
        let bad = ring.replace("<circle", "<text>x</text><circle");
        let why = save(&folder, "ring", "วง", false, &bad).unwrap_err();
        assert!(why.contains("2"), "the line is named: {why}");
        assert!(!folder.join("ring.svg").exists());
        // the wrong size: refused
        assert!(save(&folder, "ring", "วง", true, &ring).is_err(), "a 24 drawing is not the 16 px file");
        // a bad name: refused
        assert!(save(&folder, "Ring", "วง", false, &ring).is_err());
        // written as typed in a Windows box (CR LF), saved with plain new lines
        let p = save(&folder, "ring", "วงแหวน", false, &ring.replace('\n', "\r\n")).unwrap();
        assert_eq!(p, folder.join("ring.svg"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), ring);
        assert_eq!(std::fs::read_to_string(folder.join("names.txt")).unwrap(), "# Thai names\nok = ปกติ\nring = วงแหวน\n");
        assert_eq!(thai_name(&folder, "ring"), "วงแหวน");
        // the 16 px drawing, and a new icon's Thai name added at the end
        let small = add(&template(true), &shape(Tool::Line, &[(2.0, 8.0), (14.0, 8.0)]).unwrap());
        assert_eq!(save(&folder, "dash", "", true, &small).unwrap(), folder.join("16/dash.svg"));
        assert!(std::fs::read_to_string(folder.join("names.txt")).unwrap().ends_with("dash = dash\n"), "no Thai name yet: its own name");
        assert_eq!(thai_name(&folder, "dash"), "", "its own name is not a Thai one");
        // Studio draws it from the folder at once (the cache forgotten)
        assert!(crate::icons::coverage(&folder, "ring", 24).is_some_and(|c| c.iter().any(|a| *a > 128)));
        // what a new name loads: the template; an icon there: its file
        assert_eq!(load_text(&folder, "none", false), template(false));
        assert_eq!(load_text(&folder, "ring", false), ring);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The editor on a copy of phai-os's icons, photographed (PHAI_ICONS_SHOT names the file, for
    /// its 24 px drawing; the 16 px one beside it as `-16.png`): `cargo test -p phai-studio --bins
    /// iconedit -- --ignored`.
    #[test]
    #[ignore]
    fn a_picture_of_the_editor() {
        let Ok(out) = std::env::var("PHAI_ICONS_SHOT") else { return };
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../phai-os/assets/icons");
        let root = std::env::temp_dir().join(format!("phai-iconedit-shot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("16")).unwrap();
        for n in ["folder", "settings", "search", "user", "delete"] {
            std::fs::copy(assets.join(format!("{n}.svg")), root.join(format!("{n}.svg"))).unwrap();
        }
        std::fs::copy(assets.join("16/search.svg"), root.join("16/search.svg")).unwrap();
        std::fs::write(root.join("names.txt"), "folder = โฟลเดอร์
settings = ตั้งค่า
search = ค้นหา
user = ผู้ใช้
").unwrap();
        win::init();
        extern "system" fn owner_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { wm::DefWindowProcW(h, msg, w, l) }
        }
        let class = win::register("PhaiIconShotOwner", Some(owner_proc), None);
        let owner = unsafe { wm::CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), PCWSTR::null(), wm::WS_OVERLAPPEDWINDOW, 0, 0, 1200, 800, None, None, Some(win::instance()), None).unwrap() };
        open(owner, &root, Some("folder"));
        let small = out.replace(".png", "-16.png");
        // the 16 px drawing: the 24 faint behind it
        std::fs::write(root.join("16/folder.svg"), add(&template(true), "<path d=\"M2 4h4l1 1h7v7H2z\"/>")).unwrap();
        unsafe { std::env::set_var("PHAI_ICONS_SHOT", &small) };
        open(owner, &root, Some("folder-16"));
        // a Phai form's menu item: its icon chosen from the project's, by their Thai names (menudesign.rs)
        unsafe { std::env::set_var("PHAI_ASK_SHOT", out.replace(".png", "-menu.png")) };
        let choices = ["folder — โฟลเดอร์", "search — ค้นหา", "settings — ตั้งค่า"];
        use phai_ui::dialogs::Field;
        let _ = phai_ui::dialogs::ask_fields(Some(owner), "Menu item", &[Field::Text("Id (its Click method)", "open"), Field::Choice("Icon (one of the project's)", "folder — โฟลเดอร์", &choices), Field::Check("Disabled", false)]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The real window driven as a person would, from another thread: a name typed, a line
    /// dragged, a box dragged, lines clicked and taken out again, Save, Close - and the file
    /// is what was drawn, with its Thai name. `cargo test -p phai-studio --bins
    /// the_mouse_draws -- --ignored` (it opens a window).
    #[test]
    #[ignore]
    fn the_mouse_draws_and_save_writes_it() {
        let root = std::env::temp_dir().join(format!("phai-iconedit-draw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        extern "system" fn owner_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { wm::DefWindowProcW(h, msg, w, l) }
        }
        win::init();
        let class = win::register("PhaiIconDrawOwner", Some(owner_proc), None);
        let owner = unsafe { wm::CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), PCWSTR::null(), wm::WS_OVERLAPPEDWINDOW, 0, 0, 1200, 800, None, None, Some(win::instance()), None).unwrap() };
        let driver = std::thread::spawn(|| unsafe {
            let class = win::wide("PhaiIconEditor");
            let mut editor = HWND::default();
            for _ in 0..500 {
                if let Ok(h) = wm::FindWindowW(PCWSTR(class.as_ptr()), PCWSTR::null()) {
                    if wm::IsWindowVisible(h).as_bool() {
                        editor = h;
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(!editor.is_invalid(), "the editor opened");
            let item = |id: i32| wm::GetDlgItem(Some(editor), id).unwrap_or_default();
            let send = |h: HWND, msg: u32, w: usize, l: isize| {
                let mut out = 0usize;
                let r = wm::SendMessageTimeoutW(h, msg, WPARAM(w), LPARAM(l), wm::SMTO_ABORTIFHUNG, 5000, Some(&mut out));
                assert!(r.0 != 0, "message {msg:#x} answered");
            };
            let grid = item(ID_GRID);
            let mut r = RECT::default();
            let _ = wm::GetClientRect(grid, &mut r);
            let (ox, oy, unit) = grid_place(r.right, r.bottom, 24.0);
            let at = |u: f64, v: f64| {
                let (x, y) = ((ox + u * unit) as i32, (oy + v * unit) as i32);
                ((y << 16) | (x & 0xFFFF)) as isize
            };
            let words = |h: HWND, s: &str| {
                let w = win::wide(s);
                send(h, wm::WM_SETTEXT, 0, w.as_ptr() as isize);
            };
            let command = |id: i32, code: u32, from: HWND| send(editor, wm::WM_COMMAND, ((code as usize) << 16) | id as usize, from.0 as isize);
            let tool = |k: usize| {
                send(item(ID_TOOL), 0x014E, k, 0);
                command(ID_TOOL, 1, item(ID_TOOL));
            };
            let drag = |a: (f64, f64), b: (f64, f64)| {
                send(grid, wm::WM_LBUTTONDOWN, 1, at(a.0, a.1));
                send(grid, wm::WM_MOUSEMOVE, 1, at(b.0, b.1));
                send(grid, wm::WM_LBUTTONUP, 0, at(b.0, b.1));
            };
            let click = |p: (f64, f64)| {
                send(grid, wm::WM_LBUTTONDOWN, 1, at(p.0, p.1));
                send(grid, wm::WM_LBUTTONUP, 0, at(p.0, p.1));
            };
            words(item(ID_NAME), "spark");
            words(item(ID_THAI), "ประกาย");
            drag((4.0, 4.0), (20.0, 20.0));
            tool(2);
            drag((6.2, 5.9), (18.0, 14.0));
            tool(3);
            drag((12.0, 12.0), (12.0, 16.0));
            tool(1);
            for p in [(4.0, 20.0), (12.0, 16.0), (20.0, 20.0), (20.0, 20.0)] {
                click(p);
            }
            // the text is read again a moment after it changes
            std::thread::sleep(std::time::Duration::from_millis(300));
            let text = win::text_of(item(ID_TEXT));
            assert!(text.contains("<polyline points=\"4 20 12 16 20 20\"/>"), "{text}");
            command(ID_TAKE, 0, item(ID_TAKE));
            // a drag let go of with Escape adds nothing, nor does the mouse let go after it
            tool(0);
            send(grid, wm::WM_LBUTTONDOWN, 1, at(2.0, 2.0));
            send(grid, wm::WM_MOUSEMOVE, 1, at(10.0, 2.0));
            send(grid, wm::WM_KEYDOWN, km::VK_ESCAPE.0 as usize, 0);
            send(grid, wm::WM_LBUTTONUP, 0, at(10.0, 2.0));
            command(ID_SAVE, 0, item(ID_SAVE));
            command(ID_CLOSE, 0, item(ID_CLOSE));
        });
        let saved = open(owner, &root, None);
        driver.join().unwrap();
        assert!(saved, "Save wrote it");
        let text = std::fs::read_to_string(root.join("spark.svg")).expect("spark.svg");
        assert!(text.contains("<line x1=\"4\" y1=\"4\" x2=\"20\" y2=\"20\"/>"), "{text}");
        assert!(text.contains("<rect x=\"6\" y=\"6\" width=\"12\" height=\"8\" rx=\"2\"/>"), "snapped to whole units: {text}");
        assert!(text.contains("<circle cx=\"12\" cy=\"12\" r=\"4\"/>"), "{text}");
        assert!(!text.contains("polyline"), "the last shape was taken out: {text}");
        assert!(!text.contains("x1=\"2\""), "the drag Escape ended: {text}");
        assert!(!text.contains('\r'), "plain new lines");
        checked(&text);
        assert_eq!(thai_name(&root, "spark"), "ประกาย");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The grid's picture: its size, the icon's ink in the text colour, the faint guide lighter
    /// than the icon, and the place the mouse maps to is the place drawn.
    #[test]
    fn the_grid_is_drawn_where_the_mouse_lands() {
        let (w, h) = (400, 300);
        let icon = checked(&add(&template(false), "<rect x=\"2\" y=\"2\" width=\"20\" height=\"20\" fill=\"currentColor\" stroke=\"none\"/>"));
        let colours = [(255, 255, 255), (0, 0, 0), (0, 0, 0), (0, 128, 0)];
        let pic = grid_picture(w, h, 24.0, None, Some(&icon), None, colours);
        assert_eq!(pic.len(), (w * h * 4) as usize);
        let (ox, oy, unit) = grid_place(w, h, 24.0);
        assert!(unit * 24.0 <= h as f64 && ox >= 0.0 && oy >= 0.0, "the grid fits");
        let at = |u: f64, v: f64| {
            let (x, y) = ((ox + u * unit) as i32, (oy + v * unit) as i32);
            pic[((y * w + x) * 4) as usize]
        };
        assert!(at(12.3, 12.3) < 40, "the icon's middle is inked");
        assert!(at(0.5, 0.5) > 200, "its margin is not");
        let ghost = grid_picture(w, h, 24.0, Some(&icon), None, None, colours);
        let g = ghost[((((oy + 12.3 * unit) as i32) * w + (ox + 12.3 * unit) as i32) * 4) as usize];
        assert!(g > 150 && g < 250, "the guide is faint: {g}");
        // nothing breaks for a tiny or empty window
        assert_eq!(grid_picture(0, 0, 24.0, None, Some(&icon), None, colours).len(), 0);
        assert_eq!(grid_picture(5, 5, 16.0, None, Some(&icon), None, colours).len(), 100);
        assert_eq!(preview_picture(300, 100, Some(&icon), (255, 255, 255), 1.0).len(), 300 * 100 * 4);
        assert_eq!(preview_picture(30, 10, Some(&icon), (255, 255, 255), 3.0).len(), 30 * 10 * 4, "too small for the sizes: still drawn");
    }
}
