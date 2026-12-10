//! "ติดตั้งแอปนี้": a web app Studio made offers itself to be installed, in the person's words, the
//! way their device installs it (the owner, 2026-12-10: "ไม่ต้องผ่าน App Store หรือ Google Play <<<<
//! ทิ้งพวกมันไว้ข้างหลัง"):
//!
//! - **Chrome, Edge, Samsung Internet, Android**: the browser says the page can be installed
//!   (`beforeinstallprompt`, caught by the page's first lines before the program starts, kept
//!   as `window.phaiInstall`); a bar of ours with Install, which asks the browser to show its own
//!   install question.
//! - **iPhone and iPad** (no such event in any browser there): the same bar with how it is done -
//!   Share, then Add to Home Screen, with Share's own picture.
//! - **Nothing** when it runs installed already, in a frame of another page, when the person said
//!   Not now once (kept in the page's storage; never asked again), on a browser that has neither
//!   way (Firefox on a computer), or when the project turned it off
//!   (`[package.metadata.phai-web] install = "off"`: the page's `<meta name="phai-install"
//!   content="off">`).
//!
//! Its look is the theme's: a `panel` of class `card`, a `label` of class `heading`, `button`s of
//! class `primary` and `quiet` - the standard's names, so any theme of the project draws it, and
//! the page's CSS (`.phai-install`) only places it at the bottom of the screen.

use std::cell::Cell;

use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

use crate::text::t;
use crate::win;

/// The page's storage key that remembers Not now.
pub const SAID_NO: &str = "phai-install";

thread_local! {
    static OFFERED: Cell<bool> = const { Cell::new(false) };
}

fn get(o: &JsValue, name: &str) -> JsValue {
    if o.is_object() {
        Reflect::get(o, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    } else {
        JsValue::UNDEFINED
    }
}

/// The browser's own install question, kept by the page's first lines.
fn prompt_event() -> Option<JsValue> {
    let e = get(&win::window().into(), "phaiInstall");
    (e.is_object()).then_some(e)
}

/// Whether [`install`] can do something now, the page not installed yet: the browser lets it be
/// installed (Chrome, Edge, Android; it may say so only after a while), or it is an iPhone or
/// iPad, where [`install`] shows how. False on a browser with neither (Firefox on a computer).
pub fn can_install() -> bool {
    !crate::device::installed() && (prompt_event().is_some() || apple_touch())
}

/// What a program's own Install button does (a menu's "ติดตั้งแอปนี้"): the browser's own install
/// question (it may be shown once; what the person answers is theirs), or on an iPhone or iPad
/// the bar with how it is done - even after Not now, as the person asked now. Must be called
/// from a click or a key, as browsers ask.
pub fn install() {
    if crate::device::installed() {
        return;
    }
    let Some(e) = prompt_event() else {
        if apple_touch() {
            show(false);
        }
        return;
    };
    close();
    let _ = Reflect::set(&win::window().into(), &JsValue::from_str("phaiInstall"), &JsValue::NULL);
    let Ok(p) = get(&e, "prompt").dyn_into::<Function>().and_then(|f| f.call0(&e)) else { return };
    let choice = get(&e, "userChoice");
    if let Ok(choice) = choice.dyn_into::<Promise>() {
        let then = Closure::once(|c: JsValue| {
            // Dismissed in the browser's question: as Not now, never asked again.
            if get(&c, "outcome").as_string().as_deref() == Some("dismissed") {
                say_no();
            }
            close();
        });
        let _ = choice.then(&then);
        then.forget();
    }
    let _ = p;
}

/// Whether this is an iPhone, iPod or iPad - an iPad says it is a Mac, but a Mac has no touch.
fn apple_touch() -> bool {
    let nav = win::window().navigator();
    let ua = nav.user_agent().unwrap_or_default();
    let touch = get(&nav.clone().into(), "maxTouchPoints").as_f64().unwrap_or(0.0);
    ua.contains("iPhone") || ua.contains("iPad") || ua.contains("iPod") || (ua.contains("Macintosh") && touch > 1.0)
}

fn said_no() -> bool {
    win::window().local_storage().ok().flatten().and_then(|s| s.get_item(SAID_NO).ok().flatten()).as_deref() == Some("no")
}

fn say_no() {
    // Private browsing may refuse to keep it: then not asked again while the page is open.
    if let Some(s) = win::window().local_storage().ok().flatten() {
        let _ = s.set_item(SAID_NO, "no");
    }
}

fn turned_off() -> bool {
    win::document().query_selector("meta[name=phai-install]").ok().flatten().and_then(|m| m.get_attribute("content")).is_some_and(|c| c.trim() == "off")
}

fn in_frame() -> bool {
    let w = win::window();
    match w.top() {
        Ok(Some(top)) => top != w,
        _ => true,
    }
}

/// The bar taken off the page.
fn close() {
    if let Some(b) = win::document().get_element_by_id("phai-install") {
        b.remove();
    }
}

/// Once, as the program starts (`form::start`): the offer, when it should be made, as the module
/// says; on Chrome and Edge when the browser says the page can be installed (now, or later).
pub fn offer() {
    if OFFERED.with(|o| o.replace(true)) || turned_off() || in_frame() || crate::device::installed() || said_no() {
        return;
    }
    let w = win::window();
    if apple_touch() {
        show(false);
        return;
    }
    if prompt_event().is_some() {
        show(true);
    }
    // The browser may say it later (it waits until the page has been used a little).
    let later = Closure::<dyn FnMut()>::new(|| {
        if !said_no() && !crate::device::installed() && prompt_event().is_some() {
            show(true);
        }
    });
    let _ = w.add_event_listener_with_callback("phai-install", later.as_ref().unchecked_ref());
    later.forget();
    let done = Closure::<dyn FnMut()>::new(close);
    let _ = w.add_event_listener_with_callback("appinstalled", done.as_ref().unchecked_ref());
    done.forget();
}

/// The picture of Share on an iPhone or iPad (a box with an arrow up out of it), drawn here in
/// the words' colour; and Add to Home Screen's (a square with a plus).
const SHARE_SVG: &str = r#"<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12"/><path d="M8 7l4-4 4 4"/><path d="M7 10H5.5A1.5 1.5 0 0 0 4 11.5v8A1.5 1.5 0 0 0 5.5 21h13a1.5 1.5 0 0 0 1.5-1.5v-8a1.5 1.5 0 0 0-1.5-1.5H17"/></svg>"#;
const ADD_SVG: &str = r#"<svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="3"/><path d="M12 8v8M8 12h8"/></svg>"#;

fn part(tag: &str, class: &str, words: &str) -> HtmlElement {
    let e = win::make(tag);
    e.set_class_name(class);
    if !words.is_empty() {
        e.set_text_content(Some(words));
    }
    e
}

/// The bar: with Install (`button`), or with how it is done on an iPhone or iPad.
fn show(button: bool) {
    let doc = win::document();
    let (Some(body), None) = (doc.body(), doc.get_element_by_id("phai-install")) else { return };
    let bar = part("div", "phai phai-panel phai-k-panel card phai-install", "");
    bar.set_id("phai-install");
    let _ = bar.set_attribute("role", "dialog");
    let _ = bar.set_attribute("aria-label", t("Install this app"));
    let icon = part("img", "phai-install-icon", "");
    let _ = icon.set_attribute("src", "icon-192.png");
    let _ = icon.set_attribute("alt", "");
    let words = part("div", "phai-install-words", "");
    let _ = words.append_child(&part("div", "phai phai-label phai-k-label heading", t("Install this app")));
    if button {
        let _ = words.append_child(&part("div", "phai phai-label phai-k-label muted", t("Opens from the home screen, works without the network.")));
    } else {
        let steps = part("div", "phai phai-label phai-k-label muted phai-install-steps", "");
        let _ = steps.set_attribute("aria-label", t("To install: tap Share, then Add to Home Screen."));
        let one = part("span", "phai-install-step", "");
        one.set_inner_html(SHARE_SVG);
        let _ = one.append_child(&part("span", "", t("1. Tap Share")));
        let two = part("span", "phai-install-step", "");
        two.set_inner_html(ADD_SVG);
        let _ = two.append_child(&part("span", "", t("2. Add to Home Screen")));
        let _ = steps.append_child(&one);
        let _ = steps.append_child(&two);
        let _ = words.append_child(&steps);
    }
    let buttons = part("div", "phai-install-buttons", "");
    let no = part("button", "phai phai-button phai-k-button quiet", t("Not now"));
    let _ = no.set_attribute("type", "button");
    let on_no = Closure::<dyn FnMut()>::new(|| {
        say_no();
        close();
    });
    no.set_onclick(Some(on_no.as_ref().unchecked_ref()));
    on_no.forget();
    let _ = buttons.append_child(&no);
    if button {
        let yes = part("button", "phai phai-button phai-k-button primary", t("Install"));
        let _ = yes.set_attribute("type", "button");
        let on_yes = Closure::<dyn FnMut()>::new(install);
        yes.set_onclick(Some(on_yes.as_ref().unchecked_ref()));
        on_yes.forget();
        let _ = buttons.append_child(&yes);
    }
    let _ = bar.append_child(&icon);
    let _ = bar.append_child(&words);
    let _ = bar.append_child(&buttons);
    let _ = body.append_child(&bar);
}
