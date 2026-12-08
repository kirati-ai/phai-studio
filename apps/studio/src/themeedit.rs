//! The Theme Editor, as DevExpress' Skin Editor: a project's theme changed by choosing, not by
//! writing CSS.
//!
//! - The menu Ready themes: one of them makes the whole palette, light or dark (the owner,
//!   2026-12-06: "theme editor ไม่ต้องแสดง theme ด้านบน", "ควรจะเป็นเมนู ให้เลือก").
//! - On the left, every element: the Palette (the `:root` colours every control takes), then
//!   each kind of control by group, each with its states (hover, pressed, focus...), and a box to
//!   search them.
//! - In the middle, the chosen element's properties: a colour opens the colour tray; bold is set
//!   in this file, × takes it out (the theme it starts from shows again).
//! - On the right, every kind of control drawn as the theme now says; the form being designed
//!   changes too. Undo and Redo step through the changes; Save writes `theme.css` - only what
//!   was changed, the rest of the file as it was - and Cancel puts the theme back.

use std::path::{Path, PathBuf};

use phai_ui::controls;
use phai_ui::text::{t, tf};
use phai_ui::theme::{self, Color, Query, State};
use phai_ui::theme_edit;
use phai_ui::win;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::UI::Controls as cc;
use windows::Win32::UI::WindowsAndMessaging as wm;

use crate::colortray;

/// The variables of the standard themes, and what each colours.
pub const VARS: [(&str, &str); 21] = [
    ("--brand", "Brand: the one colour the accent and its shades are worked out from"),
    ("--accent", "Accent: what is chosen, the default button, ticks"),
    ("--accent-hover", "Accent under the pointer"),
    ("--accent-pressed", "Accent while pressed"),
    ("--accent-tint", "Light accent behind a hovered or chosen row"),
    ("--accent-tint-pressed", "Light accent while pressed"),
    ("--surface", "The window's background"),
    ("--raised", "Boxes and buttons: what is typed in or pressed"),
    ("--text", "Words"),
    ("--muted", "Quiet words: group titles, the status bar"),
    ("--border", "Borders of buttons and boxes"),
    ("--rule", "Thin lines that divide"),
    ("--disabled-bg", "Background of what cannot be used"),
    ("--disabled-border", "Border of what cannot be used"),
    ("--disabled-text", "Words of what cannot be used"),
    ("--icon", "Toolbar icons"),
    ("--secondary", "Secondary: the quieter intent"),
    ("--danger", "Danger: what deletes, what is wrong"),
    ("--success", "Success: done, safe"),
    ("--warning", "Warning: take care"),
    ("--info", "Info: good to know"),
];

/// Every kind of control the theme draws, as its selector: the standard's, every one of them (the
/// owner: "theme editer แสดงครบทุก control ไหม"), in the standard's order.
pub const KINDS: &[&str] = phai_ui::theme::standard::KINDS;

/// The states a rule can be for; the first is none.
pub const STATES: [&str; 7] = ["", "hover", "pressed", "focus", "disabled", "selected", "checked"];

/// The properties of a control's rule.
/// Every one a sheet may set (the owner: "มี properties ทุกอย่างที่ css จะปรับได้"): the reader's own list.
pub const PROPS: &[&str] = phai_ui::theme::PROPERTIES;

/// Each palette colour's short name; what it colours is its tooltip.
fn var_name(i: usize) -> &'static str {
    [t("Brand"), t("Accent"), t("Accent, pointed at"), t("Accent, pressed"), t("Tint"), t("Tint, pressed"), t("Background"), t("Boxes and buttons"), t("Words"), t("Quiet words"), t("Borders"), t("Dividing lines"), t("Disabled background"), t("Disabled border"), t("Disabled words"), t("Icons"), t("Secondary"), t("Danger"), t("Success"), t("Warning"), t("Info")][i]
}

/// What each kind of the standard is called in the tree, in its order.
const KIND_NAMES: [&str; 23] = ["Window", "Label", "Button", "Check box", "Option", "Text box", "Drop-down", "List", "Tree view", "Tabs", "Group", "Date", "Progress bar", "Slider", "Status bar", "Toolbar", "Menu bar", "Menu", "Month calendar", "Chart", "Picture", "Panel", "Canvas"];
// a kind added to the standard has its name here, or Studio does not build
const _: () = assert!(KIND_NAMES.len() == KINDS.len(), "a kind of the theme standard has no name in the Theme Editor");

/// What each kind is called in the tree.
fn kind_name(k: usize) -> &'static str {
    t(KIND_NAMES[k])
}

fn state_name(s: usize) -> &'static str {
    [t("Normal"), t("Under the pointer"), t("Pressed"), t("Focused"), t("Disabled"), t("Chosen"), t("Ticked")][s]
}

/// What each property is called, in [`PROPS`]' order.
const PROP_NAMES: [&str; 16] = ["Background", "Gradient", "Shadow", "Words", "Border colour", "Border width", "Corner radius", "Boldness", "Font size", "Font", "Accent (ticks, bars)", "Icon colour", "Transition", "Animation", "Room inside", "Frosted (blur behind)"];
// a property the sheet reader learns has its name here, or Studio does not build
const _: () = assert!(PROP_NAMES.len() == PROPS.len(), "a CSS property has no name in the Theme Editor");

fn prop_name(p: usize) -> &'static str {
    t(PROP_NAMES[p])
}

/// The tree's groups: their names and kinds, by place in `KINDS`.
fn groups() -> [(&'static str, &'static [usize]); 5] {
    [(t("Common"), &[0, 1, 2, 10, 20]), (t("Editors"), &[5, 6, 11, 17, 3, 4, 13]), (t("Lists"), &[7, 8, 9]), (t("Bars"), &[16, 15, 14, 12]), (t("Charts and pictures"), &[18, 19, 21])]
}

const ID_SAVE: i32 = 1;
const ID_CANCEL: i32 = 2;
const ID_UNDO: i32 = 3;
const ID_REDO: i32 = 4;
const ID_TREE: i32 = 10;
const ID_SEARCH: i32 = 11;
/// Where the tree, the properties and the preview start, design pixels from the top (the ready
/// themes are a menu now, not a row of tiles over them).
const TOP: i32 = 10;

/// The menu Gallery: `ID_PRESET + i` is `Editor::packs[i]`.
const ID_PRESET: i32 = 900;
/// The menu Mode: `ID_MODE + i` is `MODES[i]`; then whether the theme follows the computer.
const ID_MODE: i32 = 950;
/// The menu Preview: `ID_VIEW + i` is `VIEWS[i]`.
const ID_VIEW: i32 = 970;
/// Where the preview shows the theme (docs/theme-plan.md 7): Windows' own controls, a form for
/// Phai OS as phai-surface draws it, the page Studio's web build makes, or all three at once.
const VIEWS: [&str; 4] = ["Windows", "Phai OS", "Web", "All three"];
/// The Phai OS and web previews drawn again a moment after the theme stops changing.
const TIMER_VIEWS: usize = 0x7A21;

/// The preview's controls as a form for Phai OS: what the Windows preview shows, where it shows it.
const PHAI_SAMPLE: &str = r#"format = 1
[form]
name = "Preview"
title = "Preview"
size = [460, 598]
platform = "phai"

[[control]]
kind = "label"
id = "label"
text = "A label"
bounds = [16, 28, 200, 23]

[[control]]
kind = "label"
id = "muted"
text = "Quiet words"
class = "muted"
bounds = [230, 28, 200, 23]

[[control]]
kind = "button"
id = "button"
text = "Button"
bounds = [16, 60, 100, 28]

[[control]]
kind = "button"
id = "default"
text = "Default"
class = "primary"
bounds = [126, 60, 100, 28]

[[control]]
kind = "button"
id = "danger"
text = "Danger"
class = "danger"
bounds = [236, 60, 100, 28]

[[control]]
kind = "checkbox"
id = "check"
text = "Check box"
checked = true
bounds = [16, 100, 140, 24]

[[control]]
kind = "edit"
id = "edit"
text = "Words typed in"
bounds = [16, 134, 200, 23]

[[control]]
kind = "combo"
id = "combo"
text = "Drop-down"
bounds = [226, 134, 200, 23]

[[control]]
kind = "list"
id = "list"
bounds = [16, 168, 230, 110]

[[control]]
kind = "tabs"
id = "tabs"
bounds = [16, 290, 410, 30]

[[control]]
kind = "progress"
id = "progress"
value = 60
bounds = [16, 370, 410, 18]

[[control]]
kind = "slider"
id = "slider"
value = 30
bounds = [16, 398, 410, 34]

[[control]]
kind = "panel"
id = "card"
class = "card"
bounds = [16, 446, 410, 110]

[[control]]
kind = "label"
id = "in_card"
text = "A card"
bounds = [32, 462, 200, 23]
"#;

/// The page Studio's web build would make for the preview's controls, in `css` (the theme's
/// page CSS), in mode `mode` (`""` its own, `dark`, `contrast`), scaled to fit its pane by itself
/// (a pane sized again is no new page).
fn web_sample(css: &str, theme: &str, mode: &str) -> String {
    let el = |tag: &str, class: &str, b: [i32; 4], inner: &str| format!("<{tag} class=\"phai {class}\" style=\"left: {}px; top: {}px; width: {}px; height: {}px\">{inner}</{tag}>", b[0], b[1], b[2], b[3]);
    let mut body = String::new();
    body += &el("span", "phai-label", [16, 28, 200, 23], t("A label"));
    body += &el("span", "phai-label muted", [230, 28, 200, 23], t("Quiet words"));
    body += &el("button", "phai-button", [16, 60, 100, 28], t("Button"));
    body += &el("button", "phai-button primary", [126, 60, 100, 28], t("Default"));
    body += &el("button", "phai-button danger", [236, 60, 100, 28], t("Danger"));
    body += &el("label", "phai-checkbox", [16, 100, 140, 24], &format!("<input type=\"checkbox\" checked>{}", t("Check box")));
    body += &el("label", "phai-radio", [166, 100, 120, 24], &format!("<input type=\"radio\" name=\"r\" checked>{}", t("Option")));
    body += &format!("<input class=\"phai phai-edit\" style=\"left: 16px; top: 134px; width: 200px; height: 23px\" value=\"{}\">", t("Words typed in"));
    body += &el("select", "phai-combo", [226, 134, 200, 23], &format!("<option>{}</option>", t("Drop-down")));
    body += &el("div", "phai-list phai-k-list", [16, 168, 230, 110], &format!("<table><tr><th>{}</th><th>{}</th></tr><tr><td>Somchai</td><td>081</td></tr><tr class=\"selected\"><td>Monrak</td><td>02</td></tr><tr><td>Phai</td><td>1</td></tr></table>", t("Name"), t("Value")));
    body += &el("div", "phai-k-tabs", [16, 290, 410, 30], &format!("<button class=\"phai-tab selected\">{}</button><button class=\"phai-tab\">{}</button>", t("General"), t("Advanced")));
    body += &el("progress", "phai-progress", [16, 370, 410, 18], "");
    body = body.replace("<progress class=\"phai phai-progress\"", "<progress value=\"60\" max=\"100\" class=\"phai phai-progress\"");
    body += "<input type=\"range\" class=\"phai phai-slider\" value=\"30\" style=\"left: 16px; top: 398px; width: 410px; height: 34px\">";
    body += &el("div", "phai-panel card", [16, 446, 410, 110], "");
    body += &el("span", "phai-label", [32, 462, 200, 23], t("A card"));
    let script = phai_form::web::grove_script(theme).unwrap_or_default();
    format!(
        "<!doctype html><html lang=\"th\" class=\"{mode}\"><head><meta charset=\"utf-8\"><style>{}\n{css}\nhtml, body {{ background: var(--canvas, #f3f3f3); }} .phai-main.phai-window {{ width: 460px; height: 598px; right: auto; bottom: auto; transform-origin: 0 0; }}</style></head><body><div class=\"phai-window phai-main\" id=\"phai-preview\"><div class=\"phai-body\"><div class=\"phai-area\" style=\"width: 100%; height: 100%\">{body}</div></div></div>\n<script>(function () {{ var w = document.getElementById('phai-preview'); function fit() {{ w.style.transform = 'scale(' + Math.min(innerWidth / 460, innerHeight / 598, 1) + ')'; }} window.addEventListener('resize', fit); fit(); }})();</script>\n{script}\n</body></html>",
        phai_form::web::BASE_CSS
    )
}

/// The preview's Phai OS form drawn: shows its picture.
extern "system" fn phai_view_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        wm::WM_ERASEBKGND => LRESULT(1),
        wm::WM_PAINT => unsafe {
            let mut ps = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
            let dc = windows::Win32::Graphics::Gdi::BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = wm::GetClientRect(h, &mut r);
            win::fill(dc, &r, win::window_background_for(h));
            // the picture as large as the pane allows, its shape kept (drawn for the pane's size;
            // stretched meanwhile when the pane was sized again)
            PHAI_PICTURES.with(|m| {
                if let Some(p) = m.borrow().get(&(h.0 as isize)) {
                    let k = (r.right as f32 / p.w.max(1) as f32).min(r.bottom as f32 / p.h.max(1) as f32);
                    let (w, hh) = ((p.w as f32 * k) as i32, (p.h as f32 * k) as i32);
                    let info = windows::Win32::Graphics::Gdi::BITMAPINFO { bmiHeader: windows::Win32::Graphics::Gdi::BITMAPINFOHEADER { biSize: 40, biWidth: p.w, biHeight: -p.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                    let _ = windows::Win32::Graphics::Gdi::SetStretchBltMode(dc, windows::Win32::Graphics::Gdi::HALFTONE);
                    windows::Win32::Graphics::Gdi::StretchDIBits(dc, 0, 0, w, hh, 0, 0, p.w, p.h, Some(p.px.as_ptr() as *const _), &info, windows::Win32::Graphics::Gdi::DIB_RGB_COLORS, windows::Win32::Graphics::Gdi::SRCCOPY);
                }
            });
            if let Some(note) = WEB_NOTES.with(|m| m.borrow().get(&(h.0 as isize)).cloned()) {
                let mut tr = RECT { left: 12, top: 12, right: r.right - 12, bottom: r.bottom - 12 };
                win::draw_text(dc, h, &note, &mut tr, win::window_text_for(h), windows::Win32::Graphics::Gdi::DT_WORDBREAK);
            }
            let _ = windows::Win32::Graphics::Gdi::EndPaint(h, &ps);
            LRESULT(0)
        },
        wm::WM_NCDESTROY => {
            PHAI_PICTURES.with(|m| m.borrow_mut().remove(&(h.0 as isize)));
            WEB_NOTES.with(|m| m.borrow_mut().remove(&(h.0 as isize)));
            unsafe { wm::DefWindowProcW(h, msg, w, l) }
        }
        _ => unsafe { wm::DefWindowProcW(h, msg, w, l) },
    }
}

/// Told the editor when Phai Web Runtime has drawn the web preview.
const WM_WEB_DRAWN: u32 = wm::WM_APP + 0x21;
static WEB_DRAWING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WEB_AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A 24-bit BMP (bottom-up, as the runtime writes it) as pixels to show.
fn bmp_pixels(b: &[u8]) -> Option<phai_surface::pixels::Pixels> {
    let at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) };
    if b.get(0..2)? != b"BM" || u16::from_le_bytes(b.get(28..30)?.try_into().ok()?) != 24 {
        return None;
    }
    let (off, w, h) = (at(10)? as usize, at(18)? as i32, at(22)? as i32);
    let (w, up) = (w.max(0), h > 0);
    let h = h.abs();
    let row = (w as usize * 3 + 3) & !3;
    let mut p = phai_surface::pixels::Pixels::new(w, h, 1.0);
    for y in 0..h as usize {
        let src = off + if up { (h as usize - 1 - y) * row } else { y * row };
        for x in 0..w as usize {
            let i = src + x * 3;
            let (bl, g, r) = (*b.get(i)? as u32, *b.get(i + 1)? as u32, *b.get(i + 2)? as u32);
            p.px[y * w as usize + x] = 0xff00_0000 | r << 16 | g << 8 | bl;
        }
    }
    Some(p)
}

thread_local! {
    /// What a preview pane says in place of its picture (the runtime missing).
    static WEB_NOTES: std::cell::RefCell<std::collections::HashMap<isize, String>> = std::cell::RefCell::new(std::collections::HashMap::new());
    /// The Phai OS preview's picture, by its window.
    static PHAI_PICTURES: std::cell::RefCell<std::collections::HashMap<isize, phai_surface::pixels::Pixels>> = std::cell::RefCell::new(std::collections::HashMap::new());
}
const ID_FOLLOW: i32 = 960;
/// The variant chosen for the element: `VARIANTS[i]`.
const ID_VARIANT: i32 = 12;

/// The modes the editor shows and writes into (the theme's own `:root`, `:root.dark`,
/// `:root.contrast`), and what the menu calls them.
const MODES: [(&str, &str); 3] = [("", "Light (the theme's own)"), ("dark", "Dark"), ("contrast", "High contrast")];

/// The classes of the variants table an element may be shown and edited with: none, each intent,
/// each look, each size.
fn variants() -> Vec<&'static str> {
    use theme::standard;
    std::iter::once("").chain(standard::INTENTS.iter().chain(standard::LOOKS).chain(standard::SIZES).copied()).collect()
}
const ID_VAR_SWATCH: i32 = 100;
const ID_VAR_EDIT: i32 = 200;
const ID_PROP_SWATCH: i32 = 300;
const ID_PROP_EDIT: i32 = 400;
const ID_VAR_RESET: i32 = 500;
const ID_PROP_RESET: i32 = 600;

/// What a tree item stands for: the Palette, a group (nothing), or a kind in a state.
const PALETTE: isize = 0;
const GROUP: isize = -1;

fn element(kind: usize, state: usize) -> isize {
    1000 + kind as isize * 10 + state as isize
}

struct Row {
    label: HWND,
    swatch: HWND,
    edit: HWND,
    reset: HWND,
}

struct Editor {
    hwnd: HWND,
    path: PathBuf,
    /// The file as it was opened, for Cancel.
    original: String,
    /// The file as it is now.
    css: String,
    undo: Vec<String>,
    redo: Vec<String>,
    font: HFONT,
    bold: HFONT,
    tree: HWND,
    search: HWND,
    heading: HWND,
    selector_label: HWND,
    vars: Vec<Row>,
    props: Vec<Row>,
    status: HWND,
    undo_button: HWND,
    redo_button: HWND,
    /// Each kind's sample in the preview (by its place in `KINDS`), and the one shown in the chosen
    /// state now: choosing `button` > Hover shows the preview's button hovered (the owner: "มี display").
    samples: Vec<(usize, HWND)>,
    shown_in_state: Option<HWND>,
    /// What the layout moves as the window is sized: the hint, the preview's frame, Save and Cancel.
    hint: HWND,
    preview_frame: HWND,
    save: HWND,
    cancel: HWND,
    /// The element chosen: the Palette, or (kind, state).
    on: Option<(usize, usize)>,
    /// The mode shown and written into (`MODES`), and the menu that shows it.
    mode: usize,
    mode_menu: wm::HMENU,
    /// The class of the variants table the element is shown with (`variants()`), and its box.
    variant: usize,
    variant_box: HWND,
    /// The gallery's packs, as the menu Gallery lists them.
    packs: Vec<crate::gallery::Entry>,
    /// The preview shown (`VIEWS`), its menu, the Windows preview's controls (all of them), the Phai
    /// OS picture's window, the web page's browser and the folder its page is written to.
    view: usize,
    view_menu: wm::HMENU,
    preview_all: Vec<HWND>,
    phai_view: HWND,
    web_view: HWND,
    web_dir: PathBuf,
    web_shown: u32,
    web_page: String,
    /// Filling the boxes: their changes are not the person's.
    filling: bool,
    saved: bool,
}

/// The windows directly in `parent`, in order.
fn children(parent: HWND) -> Vec<HWND> {
    let mut out = Vec::new();
    let mut h = unsafe { wm::GetWindow(parent, wm::GW_CHILD) }.unwrap_or_default();
    while !h.0.is_null() {
        out.push(h);
        h = unsafe { wm::GetWindow(h, wm::GW_HWNDNEXT) }.unwrap_or_default();
    }
    out
}

/// Whether property `p` is a colour (its row has a swatch): said for each, so a property added to
/// the reader is not taken for a colour by default.
fn is_colour(p: &str) -> bool {
    matches!(p, "background" | "color" | "border-color" | "accent-color" | "icon-color")
}

fn hex(c: Color) -> String {
    colortray::hex(c)
}

impl Editor {
    fn dir(&self) -> PathBuf {
        self.path.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    /// The selector of the element chosen: `button`, `button:hover`.
    fn selector(&self) -> String {
        let (k, s) = self.on.unwrap_or((2, 0));
        let v = variants()[self.variant];
        let class = if v.is_empty() { String::new() } else { format!(".{v}") };
        if s == 0 {
            format!("{}{class}", KINDS[k])
        } else {
            format!("{}{class}:{}", KINDS[k], STATES[s])
        }
    }

    /// Where the palette's colours are written: `:root`, or the mode's own block.
    fn root(&self) -> String {
        match MODES[self.mode].0 {
            "" => ":root".into(),
            m => format!(":root.{m}"),
        }
    }

    /// The mode shown: its tick in the menu, the theme again in it, a word of where colours go.
    fn show_mode(&mut self, i: usize) {
        self.mode = i;
        unsafe {
            let _ = wm::CheckMenuRadioItem(self.mode_menu, ID_MODE as u32, (ID_MODE + MODES.len() as i32 - 1) as u32, (ID_MODE + i as i32) as u32, wm::MF_BYCOMMAND.0);
        }
        self.apply(self.css.clone());
        if i > 0 {
            win::set_text(self.status, &tf("Mode {0}: colours set now go into {1}, only what it changes", &[&t(MODES[i].1), &self.root()]));
        }
    }

    /// Whether the theme follows the computer's mode (`color-scheme: light dark` in `:root`), its
    /// tick in the menu.
    fn show_follow(&self) {
        let on = theme_edit::prop(&self.css, ":root", "color-scheme").is_some_and(|v| v.contains("dark"));
        unsafe {
            let _ = wm::CheckMenuItem(self.mode_menu, ID_FOLLOW as u32, (wm::MF_BYCOMMAND | if on { wm::MF_CHECKED } else { wm::MF_UNCHECKED }).0);
        }
    }

    /// A change by the person: the file before it kept for Undo.
    fn change(&mut self, css: String) {
        if css == self.css {
            return;
        }
        let before = self.css.clone();
        if self.apply(css) {
            self.undo.push(before);
            self.redo.clear();
            self.say_steps();
        }
    }

    /// The preview shown as `VIEWS[v]`: its menu ticked, the panes laid out, drawn.
    fn show_view(&mut self, v: usize) {
        self.view = v.min(VIEWS.len() - 1);
        unsafe {
            let _ = wm::CheckMenuRadioItem(self.view_menu, ID_VIEW as u32, (ID_VIEW + VIEWS.len() as i32 - 1) as u32, (ID_VIEW + self.view as i32) as u32, wm::MF_BYCOMMAND.0);
        }
        layout(self.hwnd);
        self.draw_views();
    }

    /// The Phai OS and web previews drawn as the theme is now, in the mode shown.
    fn draw_views(&mut self) {
        let mode = MODES[self.mode].0;
        // what the theme imports beside it (a pack the project carries) put in place
        let dir = self.dir();
        let flat = theme::flatten(&self.css, &|n| std::fs::read_to_string(dir.join(n)).map_err(|e| e.to_string())).unwrap_or_else(|_| self.css.clone());
        // in the mode shown: one mode only, as CSS says it
        let moded = if mode.is_empty() { flat.clone() } else { format!("{flat}\n:root {{ color-scheme: {mode}; }}") };
        if unsafe { wm::IsWindowVisible(self.phai_view) }.as_bool() {
            let mut r = RECT::default();
            unsafe {
                let _ = wm::GetClientRect(self.phai_view, &mut r);
            }
            if let Ok(f) = phai_form::FormFile::parse(PHAI_SAMPLE) {
                let mut f = f;
                for c in f.control.iter_mut() {
                    if let Some(tx) = c.text.clone() {
                        c.text = Some(if phai_ui::text::is_thai() { phai_ui::text::lookup(&tx).map(str::to_string).unwrap_or(tx) } else { tx });
                    }
                }
                let scale = (r.right as f32 / 460.0).min(r.bottom as f32 / 598.0).max(0.2);
                let rects: Vec<[i32; 4]> = f.control.iter().map(|c| c.bounds.unwrap_or([0, 0, 80, 24])).collect();
                let pic = crate::phaiview::picture_css(&f, &rects, scale, None, None, &moded);
                PHAI_PICTURES.with(|m| m.borrow_mut().insert(self.phai_view.0 as isize, pic));
                unsafe {
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.phai_view), None, false);
                }
            }
        }
        if unsafe { wm::IsWindowVisible(self.web_view) }.as_bool() {
            let _ = std::fs::create_dir_all(&self.web_dir);
            let page = web_sample(&phai_form::web::theme_css(&flat), &flat, mode);
            // the same page: not opened again (the engine keeps showing it)
            if page == self.web_page {
                return;
            }
            self.web_page = page.clone();
            for (name, svg) in phai_form::web::theme_files(&flat) {
                let _ = std::fs::write(self.web_dir.join(name), svg);
            }
            // drawn by Phai Web Runtime into a picture, away from the window (about a second); a
            // change while it draws waits for it, then the newest page is drawn
            self.web_shown += 1;
            let file = self.web_dir.join("page.html");
            if std::fs::write(&file, page).is_ok() {
                self.draw_web();
            }
        }
    }

    /// The web page drawn into a picture by Phai Web Runtime (`--page URL OUT.bmp`), in a thread;
    /// the editor told (`WM_WEB_DRAWN`) when it is there. One at a time: asked again while one
    /// draws, the next starts when it ends.
    fn draw_web(&mut self) {
        if WEB_DRAWING.swap(true, std::sync::atomic::Ordering::SeqCst) {
            WEB_AGAIN.store(true, std::sync::atomic::Ordering::SeqCst);
            return;
        }
        let Some(exe) = crate::phai_webview_runtime() else {
            WEB_DRAWING.store(false, std::sync::atomic::Ordering::SeqCst);
            WEB_NOTES.with(|m| m.borrow_mut().insert(self.web_view.0 as isize, t("Phai Web Runtime is not installed: the web page cannot be shown here.").to_string()));
            unsafe {
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.web_view), None, false);
            }
            return;
        };
        let url = format!("file:///{}", self.web_dir.join("page.html").to_string_lossy().replace('\\', "/"));
        let out = self.web_dir.join("page.bmp");
        let editor = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let _ = std::fs::remove_file(&out);
            let mut c = std::process::Command::new(exe);
            c.args(["--page", &url]).arg(&out).args(["--size", "460", "598"]);
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x0800_0000 /* CREATE_NO_WINDOW */);
            }
            // no pipes to wait on (what it starts may keep them open); thirty seconds at most
            c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            if let Ok(mut child) = c.spawn() {
                let start = std::time::Instant::now();
                while !out.is_file() || child.try_wait().ok().flatten().is_none() {
                    if start.elapsed() > std::time::Duration::from_secs(30) {
                        let _ = child.kill();
                        break;
                    }
                    // the picture written: done, whether or not the runtime has gone yet
                    if out.metadata().is_ok_and(|m| m.len() > 54) && start.elapsed() > std::time::Duration::from_millis(300) {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            unsafe {
                let _ = wm::PostMessageW(Some(HWND(editor as *mut _)), WM_WEB_DRAWN, WPARAM(0), LPARAM(0));
            }
        });
    }

    /// The web page's picture came: shown; the next drawn if the theme changed meanwhile.
    fn web_drawn(&mut self) {
        WEB_DRAWING.store(false, std::sync::atomic::Ordering::SeqCst);
        match std::fs::read(self.web_dir.join("page.bmp")).ok().and_then(|b| bmp_pixels(&b)) {
            Some(p) => {
                PHAI_PICTURES.with(|m| m.borrow_mut().insert(self.web_view.0 as isize, p));
                WEB_NOTES.with(|m| m.borrow_mut().remove(&(self.web_view.0 as isize)));
            }
            None => {
                WEB_NOTES.with(|m| m.borrow_mut().insert(self.web_view.0 as isize, t("Phai Web Runtime could not draw the page.").to_string()));
            }
        }
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(self.web_view), None, false);
        }
        if WEB_AGAIN.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.draw_web();
        }
    }

    fn say_steps(&self) {
        win::enable(self.undo_button, !self.undo.is_empty());
        win::enable(self.redo_button, !self.redo.is_empty());
    }

    /// The file's words changed: read as a theme, used everywhere, the boxes filled again.
    fn apply(&mut self, css: String) -> bool {
        match theme::parse_in(&css, &self.dir()) {
            Ok(th) => {
                self.css = css;
                // shown in the mode chosen in the menu, whatever the computer is set to
                let m = MODES[self.mode].0;
                crate::look::set_form(th.choose_mode((!m.is_empty()).then_some(m)));
                self.show_follow();
                theme::set_for_window(self.hwnd.0 as isize, Some((*crate::look::form_theme()).clone()));
                win::set_text(self.status, "");
                win::retheme(self.hwnd);
                if let Some(s) = crate::studio() {
                    s.after_theme_pub();
                }
                self.fill();
                // the other platforms' previews, a moment after the changes stop
                if self.view != 0 {
                    unsafe {
                        wm::SetTimer(Some(self.hwnd), TIMER_VIEWS, 300, None);
                    }
                }
                true
            }
            Err(e) => {
                win::set_text(self.status, &e.message);
                false
            }
        }
    }

    /// The theme's colours now, for the colour tray.
    fn theme_colours(&self) -> Vec<(String, Color)> {
        let cur = crate::look::form_theme();
        VARS.iter().filter_map(|(n, _)| cur.var_color(n).map(|c| (n.to_string(), c))).collect()
    }

    /// Every box from the theme as it is now - the one being typed in left alone.
    fn fill(&mut self) {
        self.filling = true;
        // the editor shows the form's theme (its samples in it), not Studio's own look
        theme::set_for_window(self.hwnd.0 as isize, Some((*crate::look::form_theme()).clone()));
        let focus = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() };
        let cur = crate::look::form_theme();
        let own_vars = theme_edit::vars(&self.css);
        for (i, (name, what)) in VARS.iter().enumerate() {
            let r = &self.vars[i];
            let v = cur.var(name).unwrap_or_default();
            if r.edit != focus {
                win::set_text(r.edit, &v);
            }
            let set = if self.mode == 0 { own_vars.iter().any(|(k, _)| k == name) } else { theme_edit::prop(&self.css, &self.root(), name).is_some() };
            win::set_font(r.label, if set { self.bold } else { self.font });
            let _ = what;
            win::set_text(r.label, var_name(i));
            win::enable(r.reset, set);
            let _ = win::set_own_style(r.swatch, &format!("background: {v}"));
        }
        match self.on {
            None => {
                win::set_text(self.heading, t("Palette"));
                win::set_text(self.selector_label, &tf("The colours every control takes - {0}", &[&self.root()]));
            }
            Some((k, s)) => {
                win::set_text(self.heading, &format!("{}  ›  {}", kind_name(k), state_name(s)));
                let sel = self.selector();
                win::set_text(self.selector_label, &sel);
                let st = State { hover: s == 1, pressed: s == 2, focus: s == 3, disabled: s == 4, selected: s == 5, checked: s == 6 };
                let v = variants()[self.variant];
                let classes: Vec<&str> = if v.is_empty() { vec![] } else { vec![v] };
                let look = cur.style(&Query { kind: KINDS[k], classes: &classes, id: None, state: st });
                for (i, p) in PROPS.iter().enumerate() {
                    let r = &self.props[i];
                    let v = match *p {
                        "background" => look.background.map(hex),
                        "color" => look.color.map(hex),
                        "border-color" => look.border_color.map(hex),
                        "accent-color" => look.accent_color.map(hex),
                        "icon-color" => look.icon_color.map(hex),
                        "border-width" => look.border_width.map(|n| n.to_string()),
                        "border-radius" => look.border_radius.map(|n| n.to_string()),
                        "padding" => look.padding.map(|n| n.to_string()),
                        "backdrop-filter" => look.blur.map(|n| match look.tone { Some((b, sa)) => format!("blur({n}px) brightness({b}) saturate({sa})"), None => format!("blur({n}px)") }),
                        "background-image" => look.gradient.as_ref().map(|g| g.css()).or(look.backdrop.map(|g| g.css())),
                        "box-shadow" => look.shadow.flatten().map(|s| s.css()),
                        _ => look.font_weight.map(|n| n.to_string()),
                    }
                    .unwrap_or_default();
                    if r.edit != focus {
                        win::set_text(r.edit, &v);
                    }
                    let set = theme_edit::prop(&self.css, &sel, p).is_some();
                    win::set_font(r.label, if set { self.bold } else { self.font });
                    win::set_text(r.label, prop_name(i));
                    win::enable(r.reset, set);
                    if is_colour(p) {
                        let _ = win::set_own_style(r.swatch, &format!("background: {}", if v.is_empty() { "transparent".into() } else { v }));
                    }
                }
            }
        }
        self.filling = false;
    }

    /// The Palette's rows, or the chosen control's.
    fn show_rows(&self) {
        let palette = self.on.is_none();
        win::show(self.variant_box, !palette);
        for r in &self.vars {
            for h in [r.label, r.swatch, r.edit, r.reset] {
                win::show(h, palette);
            }
        }
        for (i, r) in self.props.iter().enumerate() {
            for h in [r.label, r.edit, r.reset] {
                win::show(h, !palette);
            }
            win::show(r.swatch, !palette && is_colour(PROPS[i]));
        }
    }

    fn choose(&mut self, data: isize) {
        self.on = match data {
            PALETTE => None,
            GROUP => return,
            d => Some((((d - 1000) / 10) as usize % KINDS.len(), ((d - 1000) % 10) as usize % STATES.len())),
        };
        self.show_rows();
        self.fill();
        self.display();
    }

    /// The display: the chosen kind's sample in the preview shown in the chosen state (pointed at,
    /// pressed, focused...), the one shown before put back as it is.
    fn display(&mut self) {
        if let Some(h) = self.shown_in_state.take() {
            win::set_css(h, "", "");
            win::set_preview_state(h, None);
        }
        let Some((k, s)) = self.on else { return };
        let Some(&(_, h)) = self.samples.iter().find(|(kind, _)| *kind == k) else { return };
        // the sample with the variant chosen: button > danger shows the preview's button red
        win::set_css(h, variants()[self.variant], "");
        let mut st = theme::State::default();
        match STATES[s] {
            "hover" => st.hover = true,
            "pressed" => st.pressed = true,
            "focus" => st.focus = true,
            "disabled" => st.disabled = true,
            "selected" => st.selected = true,
            "checked" => st.checked = true,
            _ => {}
        }
        win::set_preview_state(h, Some(st));
        self.shown_in_state = Some(h);
    }

    /// The tree again, only what has the words searched for.
    fn fill_tree(&mut self) {
        let q = win::text_of(self.search).trim().to_lowercase();
        let has = |s: &str| q.is_empty() || s.to_lowercase().contains(&q);
        win::tree_clear(self.tree);
        if has(t("Palette")) || has("palette") || has("colour") || has("root") {
            win::tree_add(self.tree, 0, t("Palette"), -1, PALETTE);
        }
        for (group, kinds) in groups() {
            let shown: Vec<usize> = kinds.iter().copied().filter(|k| has(kind_name(*k)) || has(KINDS[*k]) || has(group)).collect();
            if shown.is_empty() {
                continue;
            }
            let g = win::tree_add(self.tree, 0, group, -1, GROUP);
            for k in shown {
                let item = win::tree_add(self.tree, g, kind_name(k), -1, element(k, 0));
                for s in 1..STATES.len() {
                    win::tree_add(self.tree, item, state_name(s), -1, element(k, s));
                }
            }
            win::tree_expand(self.tree, g);
        }
    }

    fn set_var(&mut self, i: usize, value: &str) {
        let v = value.trim();
        if theme::parse_color(v).is_none() {
            return;
        }
        let css = if self.mode == 0 { theme_edit::set_var(&self.css, VARS[i].0, v) } else { theme_edit::set_prop(&self.css, &self.root(), VARS[i].0, v) };
        self.change(css);
    }

    fn set_prop(&mut self, i: usize, value: &str) {
        let p = PROPS[i];
        let v = value.trim();
        let sel = self.selector();
        let css = if v.is_empty() {
            theme_edit::remove_prop(&self.css, &sel, p)
        } else {
            let v = if matches!(p, "border-width" | "border-radius" | "padding") && v.parse::<i32>().is_ok() {
                format!("{v}px")
            } else if p == "backdrop-filter" && v.parse::<i32>().is_ok() {
                format!("blur({v}px)")
            } else {
                v.to_string()
            };
            if theme::declarations_style(&format!("{p}: {v}")).is_err() {
                return;
            }
            theme_edit::set_prop(&self.css, &sel, p, &v)
        };
        self.change(css);
    }

    /// A pack of the gallery: the theme starts from it, letting go of the palette colours it set
    /// itself (its rules stay); a library pack is copied into the project first. Saved with Save.
    fn use_pack(&mut self, k: usize) {
        let Some(mut e) = self.packs.get(k).cloned() else { return };
        if e.place == crate::gallery::Place::Library {
            let root = crate::cargo::project_of(&self.path).unwrap_or_else(|| self.dir());
            match e.pack.dir.as_deref().map(|d| crate::gallery::bring_in(&root, d)) {
                Some(Ok(inside)) => e = inside,
                Some(Err(err)) => {
                    win::set_text(self.status, &err);
                    return;
                }
                None => return,
            }
        }
        // a pack the project carries, seen from this file's folder
        let import = match e.place {
            crate::gallery::Place::Phai => e.import(),
            _ => {
                let root = crate::cargo::project_of(&self.path).unwrap_or_else(|| self.dir());
                crate::relative_to(&self.dir(), &root.join(e.import())).unwrap_or_else(|| e.import())
            }
        };
        self.change(crate::gallery::apply(&self.css, &import));
        win::set_text(self.status, &tf("Theme \"{0}\" - every colour can still be changed on the left", &[&e.pack.title(phai_ui::text::is_thai())]));
    }

    /// The colour tray under a swatch, starting at what its box says.
    fn tray(&self, swatch: HWND, edit: HWND) -> Option<String> {
        let mut r = RECT::default();
        unsafe {
            let _ = wm::GetWindowRect(swatch, &mut r);
        }
        colortray::choose(self.hwnd, r, &win::text_of(edit), &self.theme_colours())
    }

    fn command(&mut self, id: i32, code: u16) {
        if self.filling {
            return;
        }
        match (id, code) {
            (k, 0) if (ID_PRESET..ID_PRESET + self.packs.len() as i32).contains(&k) => self.use_pack((k - ID_PRESET) as usize),
            (k, 0) if (ID_MODE..ID_MODE + MODES.len() as i32).contains(&k) => {
                self.show_mode((k - ID_MODE) as usize);
                self.draw_views();
            }
            (k, 0) if (ID_VIEW..ID_VIEW + VIEWS.len() as i32).contains(&k) => self.show_view((k - ID_VIEW) as usize),
            (ID_FOLLOW, 0) => {
                // `color-scheme: light dark` in :root, or taken out
                let css = if theme_edit::prop(&self.css, ":root", "color-scheme").is_some() { theme_edit::remove_prop(&self.css, ":root", "color-scheme") } else { theme_edit::set_prop(&self.css, ":root", "color-scheme", "light dark") };
                self.change(css);
            }
            (ID_VARIANT, 1 /* CBN_SELCHANGE */) => {
                self.variant = (win::combo_selected(self.variant_box).max(0) as usize).min(variants().len() - 1);
                self.fill();
                self.display();
            }
            (ID_SAVE, 0) => match std::fs::write(&self.path, &self.css) {
                Ok(()) => {
                    self.saved = true;
                    unsafe {
                        let _ = wm::DestroyWindow(self.hwnd);
                    }
                }
                Err(e) => win::set_text(self.status, &e.to_string()),
            },
            (ID_CANCEL, 0) => unsafe {
                let _ = wm::DestroyWindow(self.hwnd);
            },
            (ID_UNDO, 0) => {
                if let Some(before) = self.undo.pop() {
                    self.redo.push(self.css.clone());
                    self.apply(before);
                    self.say_steps();
                }
            }
            (ID_REDO, 0) => {
                if let Some(after) = self.redo.pop() {
                    self.undo.push(self.css.clone());
                    self.apply(after);
                    self.say_steps();
                }
            }
            (ID_SEARCH, 0x0300) => self.fill_tree(),
            (i, 0) if (ID_VAR_SWATCH..ID_VAR_SWATCH + VARS.len() as i32).contains(&i) => {
                let k = (i - ID_VAR_SWATCH) as usize;
                if let Some(c) = self.tray(self.vars[k].swatch, self.vars[k].edit) {
                    self.set_var(k, &c);
                }
            }
            (i, 0) if (ID_VAR_RESET..ID_VAR_RESET + VARS.len() as i32).contains(&i) => {
                let k = (i - ID_VAR_RESET) as usize;
                let css = theme_edit::remove_prop(&self.css, &self.root(), VARS[k].0);
                self.change(css);
            }
            // A colour typed: taken as soon as it reads as one.
            (i, 0x0300) if (ID_VAR_EDIT..ID_VAR_EDIT + VARS.len() as i32).contains(&i) => {
                let k = (i - ID_VAR_EDIT) as usize;
                let text = win::text_of(self.vars[k].edit);
                if theme::parse_color(text.trim()).is_some() && cur_var(VARS[k].0).as_deref() != Some(text.trim()) {
                    self.set_var(k, &text);
                }
            }
            (i, 0) if (ID_PROP_SWATCH..ID_PROP_SWATCH + PROPS.len() as i32).contains(&i) => {
                let k = (i - ID_PROP_SWATCH) as usize;
                if let Some(c) = self.tray(self.props[k].swatch, self.props[k].edit) {
                    self.set_prop(k, &c);
                }
            }
            (i, 0) if (ID_PROP_RESET..ID_PROP_RESET + PROPS.len() as i32).contains(&i) => {
                self.set_prop((i - ID_PROP_RESET) as usize, "");
            }
            // A property typed: taken when the box is left, as a half-typed number is no value.
            (i, 0x0200 /* EN_KILLFOCUS */) if (ID_PROP_EDIT..ID_PROP_EDIT + PROPS.len() as i32).contains(&i) => {
                let k = (i - ID_PROP_EDIT) as usize;
                let text = win::text_of(self.props[k].edit);
                let sel = self.selector();
                let now = theme_edit::prop(&self.css, &sel, PROPS[k]).unwrap_or_default();
                if !text.trim().is_empty() && text.trim() != now.trim_end_matches("px") && text.trim() != now {
                    self.set_prop(k, &text);
                }
            }
            _ => {}
        }
    }
}

fn cur_var(name: &str) -> Option<String> {
    crate::look::form_theme().var(name)
}

/// Everything placed for the window's size: the tree down the left,
/// the properties in the middle, the preview's frame filling the rest, the buttons along the foot.
fn layout(h: HWND) {
    let Some(e) = (unsafe { win::state::<Editor>(h) }) else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(h, &mut r);
    }
    let px = |v| win::px(h, v);
    let (cw, ch) = (r.right, r.bottom);
    let foot = ch - px(38);
    win::move_to(e.search, px(10), px(TOP), px(230), px(26));
    win::move_to(e.tree, px(10), px(TOP + 32), px(230), foot - px(10) - px(TOP + 32));
    win::move_to(e.hint, px(254), foot - px(36), px(380), px(22));
    // The preview's controls keep their places; its frame takes the room to the right and down.
    // Phai OS and the web: in their place, or (all three) beside Windows', one over the other.
    let windows = e.view == 0 || e.view == 3;
    for h in &e.preview_all {
        win::show(*h, windows);
    }
    let (top, bottom) = (px(TOP - 4), foot - px(10));
    let frame_w = if e.view == 3 { px(460) } else { (cw - px(10) - px(650)).max(px(460)) };
    win::move_to(e.preview_frame, px(650), top, frame_w, (bottom - top).max(px(598)));
    let (x, w) = if e.view == 3 { (px(650) + px(470), (cw - px(10) - px(650) - px(470)).max(px(240))) } else { (px(650), (cw - px(10) - px(650)).max(px(460))) };
    let half = (bottom - top) / 2;
    match e.view {
        1 => win::move_to(e.phai_view, x, top, w, bottom - top),
        2 => win::move_to(e.web_view, x, top, w, bottom - top),
        3 => {
            win::move_to(e.phai_view, x, top, w, half - px(4));
            win::move_to(e.web_view, x, top + half + px(4), w, bottom - top - half - px(4));
        }
        _ => {}
    }
    win::show(e.phai_view, e.view == 1 || e.view == 3);
    win::show(e.web_view, e.view == 2 || e.view == 3);
    win::move_to(e.undo_button, px(10), foot, px(84), px(28));
    win::move_to(e.redo_button, px(100), foot, px(84), px(28));
    win::move_to(e.status, px(196), foot + px(4), cw - px(196) - px(220), px(22));
    win::move_to(e.save, cw - px(200), foot, px(90), px(28));
    win::move_to(e.cancel, cw - px(100), foot, px(90), px(28));
}


/// Windows' colour dialog, starting at `start`; the colour chosen as `#rrggbb` - the colour
/// tray's "More colours".
pub fn choose_colour(owner: HWND, start: &str) -> Option<String> {
    // Beside the click that asked for it.
    phai_ui::components::choose_colour(owner, start)
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(ed) = (unsafe { win::state::<Editor>(h) }) else { return win::def(h, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            layout(h);
            if ed.view != 0 {
                unsafe {
                    wm::SetTimer(Some(h), TIMER_VIEWS, 300, None);
                }
            }
            LRESULT(0)
        }
        WM_WEB_DRAWN => {
            ed.web_drawn();
            LRESULT(0)
        }
        wm::WM_TIMER if w.0 == TIMER_VIEWS => {
            unsafe {
                let _ = wm::KillTimer(Some(h), TIMER_VIEWS);
            }
            ed.draw_views();
            LRESULT(0)
        }
        wm::WM_GETMINMAXINFO => {
            let mm = unsafe { &mut *(l.0 as *mut wm::MINMAXINFO) };
            mm.ptMinTrackSize = windows::Win32::Foundation::POINT { x: win::px(h, 1120), y: win::px(h, 700) };
            LRESULT(0)
        }
        wm::WM_COMMAND => {
            ed.command(win::loword(w.0) as i32, win::hiword(w.0));
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            const TVN_SELCHANGEDW: u32 = (-451i32) as u32;
            if hdr.hwndFrom == ed.tree {
                if hdr.code == cc::NM_CUSTOMDRAW {
                    return win::tree_custom_draw(l);
                }
                if hdr.code == TVN_SELCHANGEDW {
                    if let Some(d) = win::tree_selected(ed.tree) {
                        ed.choose(d);
                    }
                }
            }
            win::def(h, msg, w, l)
        }
        wm::WM_CLOSE => {
            unsafe {
                let _ = wm::DestroyWindow(h);
            }
            LRESULT(0)
        }
        wm::WM_DESTROY => {
            theme::set_for_window(h.0 as isize, None);
            // Closed without saving: the theme it had.
            if !ed.saved {
                if let Ok(th) = theme::parse_in(&ed.original, &ed.dir()) {
                    crate::look::set_form(th);
                    if let Some(s) = crate::studio() {
                        s.after_theme_pub();
                    }
                }
            }
            LRESULT(0)
        }
        _ => win::def(h, msg, w, l),
    }
}

/// The controls a theme is for, one of each kind, in a group on the right - each drawn as the
/// theme now says.
fn preview(parent: HWND, f: HFONT, x: i32, y: i32) -> (HWND, Vec<(usize, HWND)>) {
    let mut samples: Vec<(&str, HWND)> = Vec::new();
    let px = |v| win::px(parent, v);
    let at = |h: HWND, dx: i32, dy: i32, w: i32, ht: i32| win::move_to(h, px(x + dx), px(y + dy), px(w), px(ht));
    let g = controls::group(parent, t("Preview"), 0, f);
    at(g, 0, 0, 460, 598);
    samples.push(("group", g));
    let label = win::label(parent, t("A label"), 0, f);
    samples.push(("label", label));
    at(label, 16, 28, 200, 23);
    let muted = win::label(parent, t("Quiet words"), 0, f);
    win::set_css(muted, "muted", "");
    at(muted, 230, 28, 200, 23);
    let button = win::button(parent, t("Button"), 0, f, false);
    samples.push(("button", button));
    at(button, 16, 60, 100, 28);
    at(win::button(parent, t("Default"), 0, f, true), 126, 60, 100, 28);
    let off = win::button(parent, t("Disabled"), 0, f, false);
    win::enable(off, false);
    at(off, 236, 60, 100, 28);
    let cb = win::checkbox(parent, t("Check box"), 0, f, true);
    at(cb, 16, 100, 140, 24);
    samples.push(("checkbox", cb));
    let radio = win::radio(parent, t("Option"), 0, f, 9, true);
    samples.push(("radio", radio));
    at(radio, 166, 100, 120, 24);
    at(win::radio(parent, t("Other"), 0, f, 9, false), 296, 100, 120, 24);
    let edit = win::edit(parent, t("Words typed in"), 0, f, false);
    samples.push(("edit", edit));
    at(edit, 16, 134, 200, 23);
    let combo = win::combo(parent, 0, f, &[t("Drop-down"), t("Other")]);
    samples.push(("combo", combo));
    at(combo, 226, 134, 200, 23);
    let list = win::list(parent, 0, f, &[(t("Name"), 120), (t("Value"), 90)]);
    for (a, b) in [("Somchai", "081"), ("Monrak", "02"), ("Phai", "1")] {
        win::list_add(list, &[a, b]);
    }
    win::list_select(list, 1);
    at(list, 16, 168, 230, 110);
    samples.push(("list", list));
    let tree = win::tree(parent, 0, f);
    win::tree_items(tree, &["Thailand", "  Bangkok", "  Chiang Mai"]);
    phai_ui::props::expand_all(tree, true);
    at(tree, 256, 168, 170, 110);
    samples.push(("tree", tree));
    let tabs = controls::tabs(parent, 0, f, &[t("General"), t("Advanced")]);
    samples.push(("tabs", tabs));
    at(tabs, 16, 290, 410, 30);
    let date = win::date(parent, 0, f);
    samples.push(("date", date));
    at(date, 16, 332, 200, 23);
    at(win::number(parent, 0, f, 0, 100, 42), 226, 332, 100, 23);
    let progress = win::progress(parent, 0, 0, 100, 60);
    samples.push(("progress", progress));
    at(progress, 16, 370, 410, 18);
    let sl = win::slider(parent, 0, 0, 100, 30);
    phai_ui::props::tick_frequency(sl, 10);
    at(sl, 16, 398, 410, 34);
    samples.push(("slider", sl));
    // a chart, a picture (none yet: its frame) and a panel, in one row: the kinds a theme also gives
    // (a month calendar is chosen in the tree; Windows' cannot be drawn small enough to fit here)
    let chart = phai_ui::chart::chart(parent, 0, f);
    phai_ui::chart::set_type(chart, "column");
    phai_ui::chart::set_data_text(chart, "Month, Sales, Cost\nJan, 120, 80\nFeb, 150, 95\nMar, 135, 90");
    at(chart, 16, 440, 250, 112);
    samples.push(("chart", chart));
    let picture = phai_ui::picture::picture(parent, 0, "");
    samples.push(("picture", picture));
    at(picture, 276, 446, 74, 60);
    let panel = win::panel(parent, 0, true);
    samples.push(("panel", panel));
    at(panel, 360, 446, 74, 60);
    let status = controls::status_bar(parent, 0, f);
    controls::status_parts(status, &[120]);
    controls::status_text(status, 0, t("Ready"));
    at(status, 16, 562, 428, 26);
    samples.push(("statusbar", status));
    // The group's frame behind what it gathers, or it paints over them.
    unsafe {
        let _ = wm::SetWindowPos(g, Some(wm::HWND_BOTTOM), 0, 0, 0, 0, wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOACTIVATE);
    }
    (g, samples.into_iter().filter_map(|(k, h)| KINDS.iter().position(|x| *x == k).map(|i| (i, h))).collect())
}

/// For checking: the open editor on `kind` and `state` (`""` normal), `prop` set to `value` as
/// typed, then Save when `save`.
pub fn test_set(editor: HWND, kind: &str, state: &str, prop: &str, value: &str, save: bool) {
    let Some(e) = (unsafe { win::state::<Editor>(editor) }) else { return };
    let k = KINDS.iter().position(|x| *x == kind).unwrap_or(2);
    let s = STATES.iter().position(|x| *x == state).unwrap_or(0);
    e.choose(element(k, s));
    if let Some(i) = PROPS.iter().position(|p| *p == prop) {
        e.set_prop(i, value);
    }
    if save {
        e.command(ID_SAVE, 0);
    }
}

/// Opens the editor on the theme file `path` and waits until it is closed.
pub fn open(owner: HWND, path: &Path) {
    let Ok(css) = std::fs::read_to_string(path) else { return };
    let class = win::register("PhaiThemeEditor", Some(proc_), None);
    let title = win::wide(&tf("Theme Editor - {0}", &[&path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()]));
    // Sizable, opened filling the screen.
    let (style, ex) = phai_ui::form::frame("sizable", true, true, true, false);
    let hwnd = unsafe { wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), style, wm::CW_USEDEFAULT, wm::CW_USEDEFAULT, 100, 100, Some(owner), None, Some(win::instance()), None).unwrap_or_default() };
    let font = win::font(hwnd, 0, false);
    let bold = win::font(hwnd, 0, true);
    let px = |v| win::px(hwnd, v);
    let at = |h: HWND, x: i32, y: i32, w: i32, ht: i32| win::move_to(h, px(x), px(y), px(w), px(ht));
    // The gallery as a menu (the owner: "ควรจะเป็นเมนู ให้เลือก"; docs/theme-plan.md 6): Phai's packs,
    // a line, the project's and the person's library - the same list as Tools > Theme > Theme Gallery
    let packs = crate::gallery::entries(crate::cargo::project_of(path).as_deref());
    unsafe {
        let bar = wm::CreateMenu().unwrap_or_default();
        let list = wm::CreatePopupMenu().unwrap_or_default();
        for (i, e) in packs.iter().enumerate() {
            if i > 0 && e.place != packs[i - 1].place {
                let _ = wm::AppendMenuW(list, wm::MF_SEPARATOR, 0, PCWSTR::null());
            }
            let name = win::wide(&e.label());
            let _ = wm::AppendMenuW(list, wm::MF_STRING, (ID_PRESET + i as i32) as usize, PCWSTR(name.as_ptr()));
        }
        let title = win::wide(t("Gallery"));
        let _ = wm::AppendMenuW(bar, wm::MF_POPUP, list.0 as usize, PCWSTR(title.as_ptr()));
        let _ = wm::SetMenu(hwnd, Some(bar));
    }
    // The mode shown and edited: light, dark, high contrast in the one file; and whether a program
    // follows the computer's (the theme plan, 2)
    let mode_menu = unsafe {
        let bar = wm::GetMenu(hwnd);
        let list = wm::CreatePopupMenu().unwrap_or_default();
        for (i, (_, name)) in MODES.iter().enumerate() {
            let name = win::wide(t(name));
            let _ = wm::AppendMenuW(list, wm::MF_STRING, (ID_MODE + i as i32) as usize, PCWSTR(name.as_ptr()));
        }
        let _ = wm::AppendMenuW(list, wm::MF_SEPARATOR, 0, PCWSTR::null());
        let follow = win::wide(t("Programs follow the computer's mode"));
        let _ = wm::AppendMenuW(list, wm::MF_STRING, ID_FOLLOW as usize, PCWSTR(follow.as_ptr()));
        let title = win::wide(t("Mode"));
        let _ = wm::AppendMenuW(bar, wm::MF_POPUP, list.0 as usize, PCWSTR(title.as_ptr()));
        let _ = wm::CheckMenuRadioItem(list, ID_MODE as u32, (ID_MODE + MODES.len() as i32 - 1) as u32, ID_MODE as u32, wm::MF_BYCOMMAND.0);
        let _ = wm::DrawMenuBar(hwnd);
        list
    };
    // Where the preview shows it: Windows, Phai OS, the web, or all three (the theme plan, 7)
    let view_menu = unsafe {
        let bar = wm::GetMenu(hwnd);
        let list = wm::CreatePopupMenu().unwrap_or_default();
        for (i, name) in VIEWS.iter().enumerate() {
            if i == VIEWS.len() - 1 {
                let _ = wm::AppendMenuW(list, wm::MF_SEPARATOR, 0, PCWSTR::null());
            }
            let name = win::wide(t(name));
            let _ = wm::AppendMenuW(list, wm::MF_STRING, (ID_VIEW + i as i32) as usize, PCWSTR(name.as_ptr()));
        }
        let title = win::wide(t("Preview"));
        let _ = wm::AppendMenuW(bar, wm::MF_POPUP, list.0 as usize, PCWSTR(title.as_ptr()));
        let _ = wm::CheckMenuRadioItem(list, ID_VIEW as u32, (ID_VIEW + VIEWS.len() as i32 - 1) as u32, ID_VIEW as u32, wm::MF_BYCOMMAND.0);
        let _ = wm::DrawMenuBar(hwnd);
        list
    };
    // The elements on the left.
    let search = win::edit(hwnd, "", ID_SEARCH, font, false);
    phai_ui::props::placeholder(search, t("Search elements"));
    at(search, 10, TOP, 230, 26);
    let tree = win::tree(hwnd, ID_TREE, font);
    at(tree, 10, TOP + 32, 230, 498);
    // The chosen element's properties in the middle.
    let heading = win::label(hwnd, "", 0, bold);
    at(heading, 254, TOP, 380, 24);
    let selector_label = win::label(hwnd, "", 0, font);
    win::set_css(selector_label, "muted", "");
    at(selector_label, 254, TOP + 24, 240, 20);
    // the variants table: the element shown and edited as `button.danger`, `button.outline`...
    let names: Vec<String> = variants().iter().map(|v| if v.is_empty() { t("(no class)").to_string() } else { format!(".{v}") }).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let variant_box = win::combo(hwnd, ID_VARIANT, font, &refs);
    phai_ui::props::tooltip(variant_box, t("Show and edit it with a class of the variants table: an intent, a look or a size"));
    at(variant_box, 504, TOP + 20, 130, 300);
    let row = |label_x: i32, y: i32, swatch_id: i32, edit_id: i32, reset_id: i32| {
        let label = win::label(hwnd, "", 0, font);
        at(label, label_x, y, 170, 26);
        let swatch = win::button(hwnd, "", swatch_id, font, false);
        at(swatch, 428, y, 34, 26);
        let edit = win::edit(hwnd, "", edit_id, font, false);
        at(edit, 466, y, 136, 26);
        let reset = win::button(hwnd, "×", reset_id, font, false);
        phai_ui::props::tooltip(reset, t("Take it out of this file: the theme it starts from shows again"));
        at(reset, 606, y, 28, 26);
        Row { label, swatch, edit, reset }
    };
    // 21 colours: a little closer than the properties' rows
    let vars: Vec<Row> = (0..VARS.len()).map(|i| row(254, TOP + 52 + i as i32 * 29, ID_VAR_SWATCH + i as i32, ID_VAR_EDIT + i as i32, ID_VAR_RESET + i as i32)).collect();
    // What each palette colour colours, on its name and its swatch.
    for (i, r) in vars.iter().enumerate() {
        phai_ui::props::tooltip(r.label, t(VARS[i].1));
        phai_ui::props::tooltip(r.swatch, t(VARS[i].1));
    }
    let props: Vec<Row> = (0..PROPS.len()).map(|i| row(254, TOP + 52 + i as i32 * 32, ID_PROP_SWATCH + i as i32, ID_PROP_EDIT + i as i32, ID_PROP_RESET + i as i32)).collect();
    let hint = win::label(hwnd, t("Bold: set in this file. ×: take it out - the theme it starts from shows."), 0, font);
    win::set_css(hint, "muted", "");
    at(hint, 254, 604, 380, 22);
    // Every kind of control on the right (each of them kept, to hide them for another platform's view).
    let before = children(hwnd);
    let (preview_frame, samples) = preview(hwnd, font, 650, TOP - 4);
    let preview_all: Vec<HWND> = children(hwnd).into_iter().filter(|h| !before.contains(h)).collect();
    // Phai OS's and the web's, shown from the menu Preview
    let phai_class = win::register("PhaiThemePhaiOsView", Some(phai_view_proc), None);
    let phai_view = unsafe { wm::CreateWindowExW(Default::default(), PCWSTR(phai_class.as_ptr()), PCWSTR::null(), wm::WS_CHILD, 0, 0, 10, 10, Some(hwnd), None, Some(win::instance()), None).unwrap_or_default() };
    // the web page as Phai Web Runtime draws it (a picture; the runtime draws it apart)
    let web_view = unsafe { wm::CreateWindowExW(Default::default(), PCWSTR(phai_class.as_ptr()), PCWSTR::null(), wm::WS_CHILD, 0, 0, 10, 10, Some(hwnd), None, Some(win::instance()), None).unwrap_or_default() };
    let web_dir = std::env::temp_dir().join("phai-theme-preview").join(std::process::id().to_string());
    // Below: Undo, Redo, what happened, Save, Cancel.
    let undo_button = win::button(hwnd, t("Undo"), ID_UNDO, font, false);
    at(undo_button, 10, 646, 84, 28);
    let redo_button = win::button(hwnd, t("Redo"), ID_REDO, font, false);
    at(redo_button, 100, 646, 84, 28);
    let status = win::label(hwnd, "", 0, font);
    at(status, 196, 650, 700, 22);
    let save = win::button(hwnd, t("Save"), ID_SAVE, font, true);
    at(save, 920, 646, 90, 28);
    let cancel = win::button(hwnd, t("Cancel"), ID_CANCEL, font, false);
    at(cancel, 1020, 646, 90, 28);
    let mut ed = Box::new(Editor { hwnd, path: path.to_path_buf(), original: css.clone(), css, undo: vec![], redo: vec![], font, bold, tree, search, heading, selector_label, vars, props, status, undo_button, redo_button, samples, shown_in_state: None, hint, preview_frame, save, cancel, on: None, mode: 0, mode_menu, variant: 0, variant_box, packs, view: 0, view_menu, preview_all, phai_view, web_view, web_dir, web_shown: 0, web_page: String::new(), filling: false, saved: false });
    ed.fill_tree();
    ed.show_rows();
    ed.fill();
    ed.say_steps();
    win::set_state(hwnd, ed);
    win::theme_frame(hwnd);
    // a grove the theme draws: shown behind the editor, kept still (its controls are many; the
    // previews of Phai OS and the web show it moving)
    win::grove_still(hwnd, true);
    // its own tree, lists and boxes Windows draws in the theme it opens on (not only after a change)
    win::retheme(hwnd);
    unsafe {
        let style = wm::GetWindowLongW(hwnd, wm::GWL_STYLE) as u32;
        let exs = wm::GetWindowLongW(hwnd, wm::GWL_EXSTYLE) as u32;
        let mut r = RECT { left: 0, top: 0, right: px(1120), bottom: px(760) };
        let _ = windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi(&mut r, wm::WINDOW_STYLE(style), false, wm::WINDOW_EX_STYLE(exs), win::dpi(hwnd) as u32);
        let _ = wm::SetWindowPos(hwnd, None, 0, 0, r.right - r.left, r.bottom - r.top, wm::SWP_NOMOVE | wm::SWP_NOZORDER);
    }
    win::center_on(hwnd, owner);
    if std::env::var_os("PHAI_SHOT").is_some() {
        // A picture of the editor, for checking: `PHAI_THEME_PAGE` 1 the Button element.
        if std::env::var("PHAI_THEME_PAGE").ok().and_then(|p| p.parse::<usize>().ok()) == Some(1) {
            if let Some(e) = unsafe { win::state::<Editor>(hwnd) } {
                e.choose(element(2, 0));
                // `PHAI_THEME_VARIANT=danger`: the button shown as button.danger
                if let Some(v) = std::env::var("PHAI_THEME_VARIANT").ok().and_then(|v| variants().iter().position(|x| *x == v)) {
                    e.variant = v;
                    unsafe {
                        wm::SendMessageW(e.variant_box, 0x014E /* CB_SETCURSEL */, Some(WPARAM(v)), None);
                    }
                    e.fill();
                    e.display();
                }
            }
        }
        // `PHAI_THEME_MODE=1`: shown and edited in the dark mode
        if let Some(m) = std::env::var("PHAI_THEME_MODE").ok().and_then(|p| p.parse::<usize>().ok()).filter(|m| *m < MODES.len()) {
            if let Some(e) = unsafe { win::state::<Editor>(hwnd) } {
                e.show_mode(m);
            }
        }
        // `PHAI_THEME_PRESET=N`: the gallery's pack N used (not saved); `PHAI_TRAY_SHOT`: the colour tray
        // of the first palette colour photographed.
        if let Some(e) = unsafe { win::state::<Editor>(hwnd) } {
            if let Some(k) = std::env::var("PHAI_THEME_PRESET").ok().and_then(|p| p.parse::<usize>().ok()).filter(|k| *k < e.packs.len()) {
                e.use_pack(k);
            }
            if std::env::var_os("PHAI_TRAY_SHOT").is_some() {
                win::show_top(hwnd);
                let _ = e.tray(e.vars[0].swatch, e.vars[0].edit);
            }
        }
        // `PHAI_THEME_WIDE`: sized as a large screen fills it, to see the layout grow.
        if std::env::var_os("PHAI_THEME_WIDE").is_some() {
            unsafe {
                let _ = wm::SetWindowPos(hwnd, None, 0, 0, px(1500), px(900), wm::SWP_NOMOVE | wm::SWP_NOZORDER | wm::SWP_NOACTIVATE);
            }
        }
        // `PHAI_THEME_VIEW=N`: the preview shown as VIEWS[N] (a picture of the three platforms; after the size above)
        if let Some(v) = std::env::var("PHAI_THEME_VIEW").ok().and_then(|p| p.parse::<usize>().ok()).filter(|v| *v < VIEWS.len()) {
            if let Some(e) = unsafe { win::state::<Editor>(hwnd) } {
                e.show_view(v);
            }
        }
        win::show_top(hwnd);
        layout(hwnd);
        return;
    }
    win::show_maximized(hwnd);
    layout(hwnd);
    win::modal_loop(hwnd, owner);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The menu Gallery's packs, chosen in the editor: the palette shows each pack's own colours,
    /// and words stand out from the background in every mode.
    #[test]
    fn every_pack_of_the_gallery_makes_a_palette_that_reads() {
        let mine = "@import \"phai:light\";
:root { --accent: #ff0000; }
button { border-radius: 10px; }
";
        for e in crate::gallery::entries(None).iter().filter(|e| e.place == crate::gallery::Place::Phai) {
            let css = crate::gallery::apply(mine, &e.import());
            let th = theme::Theme::parse(&css).unwrap();
            assert_eq!(th.var_color("--brand"), e.pack.theme().unwrap().var_color("--brand"), "{}", e.pack.id);
            for m in [None, Some("dark")] {
                let th = match m {
                    Some(m) => th.in_mode(m),
                    None => th.clone(),
                };
                let get = |n: &str| th.var_color(n).unwrap();
                assert!((get("--text").luma() as i32 - get("--surface").luma() as i32).abs() > 120, "{} {m:?}", e.pack.id);
                for (name, _) in VARS.iter() {
                    assert!(th.var_color(name).is_some(), "{} {m:?}: {name}", e.pack.id);
                }
            }
        }
    }
}

#[cfg(test)]
mod view_tests {
    use super::*;

    /// The Phai OS preview's form reads, and the web preview's page holds every sample.
    #[test]
    fn the_other_platforms_previews_are_made() {
        let f = phai_form::FormFile::parse(PHAI_SAMPLE).unwrap();
        assert!(crate::phaiview::kind_of(f.control[0].kind).is_some());
        let rects: Vec<[i32; 4]> = f.control.iter().map(|c| c.bounds.unwrap()).collect();
        let pic = crate::phaiview::picture_css(&f, &rects, 1.0, None, None, "@import \"phai:grove\";");
        assert_eq!((pic.w, pic.h), (460, 598));
        let distinct: std::collections::HashSet<u32> = pic.px.iter().step_by(97).copied().collect();
        assert!(distinct.len() > 30, "a grove and controls drawn: {}", distinct.len());
        let page = web_sample(&phai_form::web::theme_css("@import \"phai:grove\";"), "@import \"phai:grove\";", "dark");
        assert!(page.contains("class=\"dark\"") && page.contains("innerWidth / 460") && page.contains("phai-panel card") && page.contains("PHAI_GROVE"));
        // the runtime's picture read: 2 x 2, bottom-up, rows to four bytes
        let mut bmp = vec![0u8; 54];
        bmp[0..2].copy_from_slice(b"BM");
        bmp[10..14].copy_from_slice(&54u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&2i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&2i32.to_le_bytes());
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        bmp.extend_from_slice(&[0, 0, 255, 0, 255, 0, 0, 0]); // the bottom row: red, green
        bmp.extend_from_slice(&[255, 0, 0, 255, 255, 255, 0, 0]); // the top row: blue, white
        let p = bmp_pixels(&bmp).unwrap();
        assert_eq!(p.px, vec![0xff0000ff, 0xffffffff, 0xffff0000, 0xff00ff00]);
        assert!(bmp_pixels(b"nothing").is_none());
    }
}
