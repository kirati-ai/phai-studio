//! A grid's pages on the web, as on Windows (phai-ui's grid): PageSize puts a paging bar under the
//! rows - the arrows, the page numbers (1 ... 4 5 [6] 7 8 ... 40, PageButtons), "Rows a-b of n"
//! and the rows a page. Two ways, the same as Windows':
//!
//! - **The grid's own**: the program fills every row; the grid keeps them all and shows a page.
//!   A row changed, added or taken out on a page is kept when another page is shown.
//! - **The program's**: with PageChanged heard (`form::on(h, "phai-page", ...)`), a page chosen
//!   raises it; the program fills that page and says how many rows there are in all ([`set_total`]).
//!
//! The bar is a `div.phai-pager` inside the grid, held at its bottom (`position: sticky`) so it
//! stays under the rows while they scroll. Its buttons take the theme's `button.pager`,
//! `button.pager-page`, `button.pager-current` and `button.pager-gap`.

use std::cell::RefCell;
use std::collections::HashMap;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{HtmlElement, HtmlSelectElement};

use crate::paging::{page_slots, PAGE_BUTTONS, PAGE_SIZES};
use crate::win::{el, make, HWND};

/// The DOM event a grid raises when another page is chosen and the program fills the pages -
/// PageChanged.
pub const PAGE_EVENT: &str = "phai-page";

#[derive(Default)]
struct Paging {
    /// Rows a page; 0: no paging.
    size: usize,
    page: usize,
    /// The grid's own: every row, with its tag; the page shown stands for `all[page * size..][..shown]`.
    all: Vec<(usize, Vec<String>)>,
    shown: usize,
    by_program: bool,
    /// The program's: the rows in all.
    total: usize,
    /// Page number buttons; `None`: [`PAGE_BUTTONS`].
    buttons: Option<usize>,
}

thread_local! {
    static PAGING: RefCell<HashMap<u32, Paging>> = RefCell::new(HashMap::new());
}

fn with<R>(h: HWND, f: impl FnOnce(&mut Paging) -> R) -> R {
    PAGING.with(|m| f(m.borrow_mut().entry(h.0).or_default()))
}

fn body_of(h: HWND) -> Option<web_sys::Element> {
    el(h)?.query_selector("tbody").ok().flatten()
}

/// The rows the grid shows now, each with its tag (`data-tag`; 0 for a row without one).
fn shown_rows(h: HWND) -> Vec<(usize, Vec<String>)> {
    crate::ctl::tagged_rows_shown(h)
}

/// Whether the grid pages its own rows (PageSize set, PageChanged not heard).
pub(crate) fn own(h: HWND) -> bool {
    with(h, |p| p.size > 0 && !p.by_program)
}

/// Rows a page: `size`, the bar under the rows; 0, every row and no bar - PageSize.
pub fn set_page_size(h: HWND, size: usize) {
    if with(h, |p| p.size == size) {
        return;
    }
    let own = !with(h, |p| p.by_program);
    if own {
        sync_page(h);
    }
    let first = with(h, |p| p.page * p.size.max(1));
    if size == 0 {
        // Every row back in the grid.
        let all = with(h, |p| {
            p.size = 0;
            p.page = 0;
            p.shown = 0;
            std::mem::take(&mut p.all)
        });
        if let Some(b) = bar(h) {
            b.remove();
        }
        if own && !all.is_empty() {
            show_rows(h, &all);
        }
        return;
    }
    with(h, |p| {
        p.size = size;
        p.page = first / size;
    });
    if bar(h).is_none() {
        make_bar(h);
    }
    if own {
        if with(h, |p| p.all.is_empty()) {
            // The rows the grid has now become its pages.
            let rows = shown_rows(h);
            with(h, |p| {
                p.all = rows;
                p.shown = 0;
            });
        }
        let last = page_count(h).saturating_sub(1);
        with(h, |p| p.page = p.page.min(last));
        show_page(h);
    } else {
        update_bar(h);
        page_changed(h);
    }
}

/// PageChanged: the program asked to fill the page shown.
fn page_changed(h: HWND) {
    if let (Some(e), Ok(ev)) = (el(h), web_sys::Event::new(PAGE_EVENT)) {
        let _ = e.dispatch_event(&ev);
    }
}

pub fn page_size(h: HWND) -> usize {
    with(h, |p| p.size)
}

/// The page shown, from 0.
pub fn page(h: HWND) -> usize {
    with(h, |p| p.page)
}

/// The rows in all: the program's count, or every row the grid holds.
pub fn total_rows(h: HWND) -> usize {
    let (size, by_program, total, all, shown) = with(h, |p| (p.size, p.by_program, p.total, p.all.len(), p.shown));
    if by_program {
        return total;
    }
    let now = body_of(h).map(|b| b.children().length() as usize).unwrap_or(0);
    if size == 0 {
        now
    } else {
        all - shown.min(all) + now
    }
}

pub fn page_count(h: HWND) -> usize {
    let size = with(h, |p| p.size).max(1);
    total_rows(h).div_ceil(size).max(1)
}

/// The program's paging: the grid keeps no rows but the page it is given, and raises
/// [`PAGE_EVENT`] when another is chosen. Hearing PageChanged turns it on.
pub fn set_paged_by_program(h: HWND, on: bool) {
    with(h, |p| {
        p.by_program = on;
        p.all.clear();
        p.shown = 0;
    });
    update_bar(h);
}

/// The program's paging: the rows in all, for the bar.
pub fn set_total(h: HWND, total: usize) {
    with(h, |p| p.total = total);
    update_bar(h);
}

/// Page `p` (from 0) shown: the grid's own, or the program asked for it.
pub fn set_page(h: HWND, p: usize) {
    if with(h, |x| x.size) == 0 {
        return;
    }
    let p = p.min(page_count(h).saturating_sub(1));
    if with(h, |x| x.by_program) {
        with(h, |x| x.page = p);
        update_bar(h);
        page_changed(h);
    } else {
        sync_page(h);
        with(h, |x| x.page = p);
        show_page(h);
    }
}

/// The program's paging: page `p` made the page shown without asking for it - the program moves
/// there itself (a new table, a row added at the end) and fills it.
pub fn move_to_page(h: HWND, p: usize) {
    with(h, |x| x.page = p);
    let last = page_count(h).saturating_sub(1);
    with(h, |x| x.page = x.page.min(last));
    update_bar(h);
}

/// Page number buttons on the bar: `n` of them (0: only the arrows) - PageButtons.
pub fn set_page_buttons(h: HWND, n: usize) {
    with(h, |p| p.buttons = Some(n));
    update_bar(h);
}

pub fn page_buttons(h: HWND) -> usize {
    with(h, |p| p.buttons.unwrap_or(PAGE_BUTTONS))
}

/// The grid's own paging: rows filled are all its rows, the first page shown. False when the
/// grid does not page its own rows - the caller fills it as always.
pub(crate) fn filled(h: HWND, rows: Vec<(usize, Vec<String>)>) -> bool {
    if !own(h) {
        return false;
    }
    with(h, |p| {
        p.all = rows;
        p.page = 0;
        p.shown = 0;
    });
    show_page(h);
    true
}

/// The rows emptied: every page of the grid's own. (The program's page stays the page it is
/// filling: it empties the grid, then fills it.)
pub(crate) fn cleared(h: HWND) {
    if !own(h) {
        update_bar(h);
        return;
    }
    with(h, |p| {
        p.all.clear();
        p.shown = 0;
        p.page = 0;
    });
    update_bar(h);
}

/// Every row with its tag, on every page (the grid's own paging), or the grid's rows.
pub(crate) fn all_tagged(h: HWND) -> Vec<(usize, Vec<String>)> {
    if !own(h) {
        return shown_rows(h);
    }
    sync_page(h);
    with(h, |p| p.all.clone())
}

/// The page shown put back among the rest: what was changed, added or deleted on it kept.
fn sync_page(h: HWND) {
    if !own(h) {
        return;
    }
    let rows = shown_rows(h);
    with(h, |p| {
        let start = (p.page * p.size).min(p.all.len());
        let end = (start + p.shown).min(p.all.len());
        p.shown = rows.len();
        p.all.splice(start..end, rows);
    });
}

/// The grid's own page shown from `all`.
fn show_page(h: HWND) {
    let rows = with(h, |p| {
        let start = (p.page * p.size).min(p.all.len());
        let end = (start + p.size).min(p.all.len());
        p.shown = end - start;
        p.all[start..end].to_vec()
    });
    show_rows(h, &rows);
    update_bar(h);
}

/// The grid emptied and given `rows` with their tags.
fn show_rows(h: HWND, rows: &[(usize, Vec<String>)]) {
    crate::ctl::put_rows(h, rows);
}

/// The grid's paging bar, when it has one.
pub fn bar(h: HWND) -> Option<HtmlElement> {
    el(h)?.query_selector(":scope > .phai-pager").ok().flatten().and_then(|e| e.dyn_into().ok())
}

/// The bar made, its clicks and its choice of rows a page heard once - what is in it is drawn
/// again by [`update_bar`].
fn make_bar(h: HWND) {
    let Some(grid) = el(h) else { return };
    let b = make("div");
    b.set_class_name("phai-pager");
    let _ = grid.append_child(&b);
    let click = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
        let Some(btn) = ev.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()).and_then(|t| t.closest("button").ok().flatten()) else { return };
        if btn.has_attribute("disabled") {
            return;
        }
        let (page, pages) = (page(h), page_count(h));
        match btn.get_attribute("data-go").as_deref() {
            Some("first") => set_page(h, 0),
            Some("prev") => set_page(h, page.saturating_sub(1)),
            Some("next") => set_page(h, page + 1),
            Some("last") => set_page(h, pages.saturating_sub(1)),
            Some(n) => {
                if let Ok(p) = n.parse::<usize>() {
                    set_page(h, p);
                }
            }
            None => {}
        }
    });
    let _ = b.add_event_listener_with_callback("click", click.as_ref().unchecked_ref());
    click.forget();
    let change = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| {
        let Some(s) = ev.target().and_then(|t| t.dyn_into::<HtmlSelectElement>().ok()) else { return };
        if let Ok(size) = s.value().parse::<usize>() {
            set_page_size(h, size);
        }
    });
    let _ = b.add_event_listener_with_callback("change", change.as_ref().unchecked_ref());
    change.forget();
    // A double-click on the bar is not one under the last row (that adds a row).
    let stop = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev: web_sys::Event| ev.stop_propagation());
    let _ = b.add_event_listener_with_callback("dblclick", stop.as_ref().unchecked_ref());
    stop.forget();
}

fn button(text: &str, class: &str, go: Option<String>, on: bool) -> HtmlElement {
    let b = make("button");
    b.set_text_content(Some(text));
    let _ = b.set_attribute("type", "button");
    b.set_class_name(&format!("phai phai-button {class}{}", if on { "" } else { " disabled" }));
    if let Some(go) = go {
        let _ = b.set_attribute("data-go", &go);
    }
    if !on {
        let _ = b.set_attribute("disabled", "");
    }
    b
}

/// The bar's words and buttons as the page now stands.
fn update_bar(h: HWND) {
    let Some(b) = bar(h) else { return };
    let (size, page, by_program, shown) = with(h, |p| (p.size.max(1), p.page, p.by_program, p.shown));
    let on_page = if by_program { body_of(h).map(|b| b.children().length() as usize).unwrap_or(0) } else { shown };
    let total = total_rows(h);
    let pages = page_count(h);
    let from = if on_page == 0 { 0 } else { page * size + 1 };
    let to = page * size + on_page;
    let n = page_buttons(h);
    let words = if n > 0 { crate::text::tf("Rows {0}-{1} of {2}", &[&from, &to, &total]) } else { crate::text::tf("Rows {0}-{1} of {2} \u{00B7} page {3} of {4}", &[&from, &to, &total, &(page + 1), &pages]) };
    let (first, last) = (page == 0, page + 1 >= pages);
    b.set_inner_html("");
    let add = |e: &HtmlElement| {
        let _ = b.append_child(e);
    };
    add(&button("\u{00AB}", "pager", Some("first".into()), !first));
    add(&button("\u{2039}", "pager", Some("prev".into()), !first));
    for slot in page_slots(page, pages, n) {
        match slot {
            Some(p) if p == page => add(&button(&(p + 1).to_string(), "pager-current", None, false)),
            Some(p) => add(&button(&(p + 1).to_string(), "pager-page", Some(p.to_string()), true)),
            None => add(&button("\u{2026}", "pager-gap", None, false)),
        }
    }
    add(&button("\u{203A}", "pager", Some("next".into()), !last));
    add(&button("\u{00BB}", "pager", Some("last".into()), !last));
    let info = make("span");
    info.set_class_name("phai-pager-info");
    info.set_text_content(Some(&words));
    add(&info);
    let label = make("span");
    label.set_class_name("phai-pager-label muted");
    label.set_text_content(Some(crate::text::t("Rows per page")));
    add(&label);
    let select = make("select");
    select.set_class_name("phai phai-combo");
    let mut sizes: Vec<usize> = PAGE_SIZES.to_vec();
    if !sizes.contains(&size) {
        sizes.push(size);
        sizes.sort();
    }
    for s in sizes {
        let o = make("option");
        o.set_text_content(Some(&s.to_string()));
        let _ = o.set_attribute("value", &s.to_string());
        if s == size {
            let _ = o.set_attribute("selected", "");
        }
        let _ = select.append_child(&o);
    }
    add(&select);
}
