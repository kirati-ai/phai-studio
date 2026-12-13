//! A chart's series editor, as the Data grid's column editor: the series down the left (each
//! named by its heading in the chart's data), the chosen one's own settings beside them - its
//! kind (a line among columns), colour, line width and style, smooth or in steps, marker and its
//! size, fill and opacity, which axis (Y or Y2 on the right), values written on it, shown or
//! hidden, its name in the legend, empty points and a trend line. Each setting is phai-chart's
//! (`STYLE_NAMES`), kept in the form as `[[control.series_props]]`; an empty box is the chart's own.

use std::collections::BTreeMap;

use phai_ui::text::{t, tf};
use phai_ui::win;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::UI::Controls as cc;
use windows::Win32::UI::WindowsAndMessaging as wm;

/// A series' own settings, by name, as words; one not there is the chart's own.
pub type Settings = BTreeMap<String, String>;

const ID_LIST: i32 = 10;
const ID_RESET: i32 = 11;
const ID_FIRST: i32 = 100;
const ID_OK: i32 = 1;
const ID_CANCEL: i32 = 2;

/// The words beside each setting, by its name.
fn label(name: &str) -> &'static str {
    match name {
        "type" => t("Drawn as"),
        "color" => t("Colour"),
        "width" => t("Line width"),
        "dash" => t("Line style"),
        "smooth" => t("Smooth"),
        "step" => t("In steps"),
        "marker" => t("Marker"),
        "marker_size" => t("Marker size"),
        "fill" => t("Filled under"),
        "opacity" => t("Opacity"),
        "axis" => t("Axis"),
        "show_values" => t("Values written"),
        "value_format" => t("Value format"),
        "visible" => t("Visible"),
        "legend_text" => t("Name in the legend"),
        "empty" => t("Empty points"),
        "trend" => t("Trend line"),
        "trend_forward" => t("Trend ahead"),
        "error_bars" => t("Error bars"),
        "value_position" => t("Value position"),
        "value_words" => t("Value words"),
        _ => "",
    }
}

/// What a setting's box offers: its choices (the first, empty, the chart's own), or none for words.
fn choices(hint: &str) -> Option<Vec<&str>> {
    match hint {
        "bool" => Some(vec!["", "true", "false"]),
        h if h.contains('|') => {
            let mut v: Vec<&str> = h.split('|').collect();
            if v.first() != Some(&"") {
                v.insert(0, "");
            }
            Some(v)
        }
        _ => None,
    }
}

struct Dialog {
    series: Vec<String>,
    all: Vec<Settings>,
    list: HWND,
    /// Each setting's name, label and box.
    rows: Vec<(&'static str, HWND, HWND)>,
    buttons: Vec<(i32, HWND)>,
    loading: bool,
    ok: bool,
    done: bool,
}

fn state<'a>(h: HWND) -> Option<&'a mut Dialog> {
    unsafe { win::state::<Dialog>(h) }
}

/// Edits the settings of `series` (their names), `now` as the form has them; all of them as they
/// are when OK is pressed, as many as there are series, those with none empty.
pub fn edit(owner: HWND, series: Vec<String>, now: Vec<Settings>) -> Option<Vec<Settings>> {
    win::init();
    let class = win::register("PhaiSeriesEditor", Some(proc_), None);
    let title = win::wide(t("Chart Series"));
    let mut all = now;
    all.resize(series.len().max(all.len()), Settings::new());
    unsafe {
        let hwnd = wm::CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), PCWSTR(title.as_ptr()), wm::WS_POPUP | wm::WS_CAPTION | wm::WS_SYSMENU | wm::WS_THICKFRAME | wm::WS_CLIPCHILDREN, 0, 0, 100, 100, Some(owner), None, Some(win::instance()), None).unwrap_or_default();
        let font = win::font(hwnd, 0, false);
        let list = win::list(hwnd, ID_LIST, font, &[(t("Series"), 200)]);
        win::grid_lines(list);
        let mut rows = Vec::new();
        for (k, (name, hint)) in phai_ui::chart::SERIES_NAMES.iter().enumerate() {
            let id = ID_FIRST + k as i32;
            let b = match choices(hint) {
                // a trend's moving average takes its count: typed in
                Some(c) => {
                    let shown: Vec<&str> = c.iter().map(|w| if w.is_empty() { t("(the chart's)") } else { w }).collect();
                    win::combo_with(hwnd, id, font, &shown, *name == "trend")
                }
                None => win::edit(hwnd, "", id, font, false),
            };
            rows.push((*name, win::label(hwnd, label(name), 0, font), b));
        }
        let mut buttons = Vec::new();
        for (id, text) in [(ID_RESET, t("As the Chart")), (ID_OK, t("OK")), (ID_CANCEL, t("Cancel"))] {
            buttons.push((id, win::button(hwnd, text, id, font, id == ID_OK)));
        }
        win::set_state(hwnd, Box::new(Dialog { series, all, list, rows, buttons, loading: false, ok: false, done: false }));
        fill_list(hwnd, 0);
        let (w, h) = (win::px(hwnd, 760), win::px(hwnd, 600));
        let _ = wm::SetWindowPos(hwnd, None, 0, 0, w, h, wm::SWP_NOZORDER | wm::SWP_NOMOVE);
        win::center_on(hwnd, owner);
        layout(hwnd);
        win::theme_frame(hwnd);
        win::enable(owner, false);
        win::show_top(hwnd);
        let mut msg = wm::MSG::default();
        // PHAI_SERIES_SHOT: a picture of the dialog, for checking its layout, and the end.
        if let Ok(out) = std::env::var("PHAI_SERIES_SHOT") {
            while wm::PeekMessageW(&mut msg, None, 0, 0, wm::PM_REMOVE).as_bool() {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
            let _ = phai_ui::shot::save(hwnd, std::path::Path::new(&out));
            std::process::exit(0);
        }
        while state(hwnd).is_some_and(|d| !d.done) {
            if !wm::GetMessageW(&mut msg, None, 0, 0).as_bool() {
                wm::PostQuitMessage(msg.wParam.0 as i32);
                break;
            }
            if !wm::IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
        }
        let out = state(hwnd).filter(|d| d.ok).map(|d| d.all.clone());
        win::enable(owner, true);
        let _ = wm::SetForegroundWindow(owner);
        let _ = wm::DestroyWindow(hwnd);
        out
    }
}

fn chosen(d: &Dialog) -> Option<usize> {
    let i = unsafe { wm::SendMessageW(d.list, cc::LVM_GETNEXTITEM, Some(WPARAM(usize::MAX)), Some(LPARAM(2))).0 };
    usize::try_from(i).ok().filter(|i| *i < d.all.len())
}

/// A series' line in the list: its name, and how many of its own settings it has.
fn line_of(d: &Dialog, k: usize) -> String {
    let name = d.series.get(k).cloned().unwrap_or_else(|| tf("Series {0}", &[&(k + 1)]));
    match d.all[k].len() {
        0 => name,
        n => format!("{name}  ({n})"),
    }
}

fn fill_list(h: HWND, at: usize) {
    let Some(d) = state(h) else { return };
    unsafe {
        wm::SendMessageW(d.list, cc::LVM_DELETEALLITEMS, None, None);
    }
    for k in 0..d.all.len() {
        win::list_add(d.list, &[&line_of(d, k)]);
    }
    if !d.all.is_empty() {
        win::list_select(d.list, at.min(d.all.len() - 1));
    }
    load(h);
}

/// The chosen series' settings into the boxes.
fn load(h: HWND) {
    let Some(d) = state(h) else { return };
    d.loading = true;
    let at = chosen(d);
    let s = at.and_then(|i| d.all.get(i)).cloned().unwrap_or_default();
    for (k, (name, _, b)) in d.rows.iter().enumerate() {
        win::enable(*b, at.is_some());
        let v = s.get(*name).cloned().unwrap_or_default();
        match choices(phai_ui::chart::SERIES_NAMES[k].1) {
            Some(c) => match c.iter().position(|w| *w == v) {
                Some(i) => unsafe {
                    wm::SendMessageW(*b, 0x014E /* CB_SETCURSEL */, Some(WPARAM(i)), None);
                },
                // a value of its own (a moving average's count): as typed
                None => win::set_text(*b, &v),
            },
            None => win::set_text(*b, &v),
        }
    }
    d.loading = false;
}

/// The boxes into the chosen series.
fn store(h: HWND) {
    let Some(d) = state(h) else { return };
    if d.loading {
        return;
    }
    let Some(i) = chosen(d) else { return };
    let mut s = Settings::new();
    for (k, (name, _, b)) in d.rows.iter().enumerate() {
        let v = match choices(phai_ui::chart::SERIES_NAMES[k].1) {
            Some(c) => {
                let sel = win::combo_selected(*b);
                match usize::try_from(sel).ok().and_then(|i| c.get(i)) {
                    Some(w) => w.to_string(),
                    None => win::text_of(*b).trim().to_string(),
                }
            }
            None => win::text_of(*b).trim().to_string(),
        };
        if !v.is_empty() && v != t("(the chart's)") {
            s.insert(name.to_string(), v);
        }
    }
    d.all[i] = s;
    let line = line_of(d, i);
    phai_ui::grid::set_cell(d.list, i, 0, &line);
}

fn command(h: HWND, id: i32, code: u32) {
    let Some(d) = state(h) else { return };
    match id {
        ID_OK => {
            store(h);
            d.ok = true;
            d.done = true;
        }
        ID_CANCEL => d.done = true,
        ID_RESET => {
            if let Some(i) = chosen(d) {
                d.all[i].clear();
                fill_list(h, i);
            }
        }
        _ if id >= ID_FIRST => {
            // a box typed in (EN_CHANGE, CBN_EDITCHANGE) or a choice made (CBN_SELCHANGE)
            if matches!(code, 0x0300 | 5 | 1) {
                store(h);
            }
        }
        _ => {}
    }
}

fn layout(h: HWND) {
    let Some(d) = state(h) else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = wm::GetClientRect(h, &mut r);
    }
    let px = |v| win::px(h, v);
    let (m, row, gap) = (px(12), px(24), px(6));
    let button = |id: i32| d.buttons.iter().find(|(i, _)| *i == id).map(|(_, b)| *b).unwrap_or_default();
    let by = r.bottom - m - row;
    let list_w = px(230).min((r.right - 2 * m) / 3).max(px(120));
    win::move_to(d.list, m, m, list_w, by - gap - m * 2 - row - gap);
    win::move_to(button(ID_RESET), m, by - gap - m - row, list_w, row);
    let x = m + list_w + px(16);
    let label_w = px(150);
    let box_w = r.right - m - x - label_w - gap;
    let mut y = m;
    for (_, label, b) in &d.rows {
        win::move_to(*label, x, y + px(3), label_w, row);
        let combo = win::kind_of(*b) == Some(win::Kind::Combo);
        win::move_to(*b, x + label_w + gap, y, box_w, if combo { px(200) } else { row });
        y += row + gap;
    }
    win::move_to(button(ID_CANCEL), r.right - m - px(90), by, px(90), row);
    win::move_to(button(ID_OK), r.right - m - px(90) * 2 - gap, by, px(90), row);
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(d) = state(h) else { return win::def(h, msg, w, l) };
    match msg {
        wm::WM_SIZE => {
            layout(h);
            LRESULT(0)
        }
        wm::WM_NOTIFY => {
            let hdr = unsafe { &*(l.0 as *const cc::NMHDR) };
            if hdr.hwndFrom == d.list && hdr.code == cc::LVN_ITEMCHANGED {
                let nm = unsafe { &*(l.0 as *const cc::NMLISTVIEW) };
                if nm.uNewState & cc::LVIS_SELECTED.0 != 0 {
                    load(h);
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
            d.done = true;
            LRESULT(0)
        }
        _ => win::def(h, msg, w, l),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_has_its_words_and_its_box() {
        for (name, hint) in phai_ui::chart::SERIES_NAMES {
            assert!(!label(name).is_empty(), "{name} has no label");
            if let Some(c) = choices(hint) {
                assert_eq!(c[0], "", "{name}: the chart's own first");
                assert!(c.len() >= 3, "{name}: {c:?}");
            }
        }
        assert_eq!(choices("bool"), Some(vec!["", "true", "false"]));
        assert_eq!(choices("y|y2"), Some(vec!["", "y", "y2"]));
        assert_eq!(choices("|true|false"), Some(vec!["", "true", "false"]));
        assert_eq!(choices("color"), None);
    }
}
