//! What the machine is, on a web page or a PWA: [`now`] reads [`Device`] (the same set as on
//! Windows and Phai OS: phai-ui's `device_info.rs`), [`on_change`] says when it changes - from
//! the browser's own events, not by asking again and again. Each value from what the browser
//! gives (MDN's pages of the same names); a browser that does not give one leaves it unknown:
//!
//! - the time zone, calendar and digits: `Intl.DateTimeFormat().resolvedOptions()` (`timeZone`,
//!   `calendar`, `numberingSystem`), the offset `-Date.getTimezoneOffset()`;
//! - languages: `navigator.languages`; online: `navigator.onLine` with `online`/`offline`;
//!   the network's kind: `navigator.connection.type` (Chrome on Android; elsewhere unknown);
//! - the battery: `navigator.getBattery()` (Chrome and Edge; not Safari or Firefox: unknown);
//! - the screen: `screen.width`/`height` as turned now, `devicePixelRatio`, touch:
//!   `navigator.maxTouchPoints`; dark and reduce motion: `prefers-color-scheme`,
//!   `prefers-reduced-motion`;
//! - cores: `navigator.hardwareConcurrency`; memory: `navigator.deviceMemory` (Chrome, in steps,
//!   8 at most); storage: `navigator.storage.estimate()` (this page's own use and what it may
//!   still use);
//! - being looked at: `document.visibilityState`; installed: `display-mode` standalone,
//!   fullscreen or minimal-ui, or `navigator.standalone` (iPhone and iPad).

#[path = "../../phai-ui/src/device_info.rs"]
mod info;
pub use info::*;

pub use crate::install::{can_install, install};

use std::cell::RefCell;

use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::win;

/// `o.name`, undefined when `o` is not an object or has none.
fn get(o: &JsValue, name: &str) -> JsValue {
    if o.is_object() || o.is_function() {
        Reflect::get(o, &JsValue::from_str(name)).unwrap_or(JsValue::UNDEFINED)
    } else {
        JsValue::UNDEFINED
    }
}

/// `o.name()`, if it is a function.
fn call0(o: &JsValue, name: &str) -> JsValue {
    get(o, name).dyn_into::<Function>().ok().and_then(|f| f.call0(o).ok()).unwrap_or(JsValue::UNDEFINED)
}

fn matches(query: &str) -> Option<bool> {
    win::window().match_media(query).ok().flatten().map(|m| m.matches())
}

fn text(v: JsValue) -> Option<String> {
    v.as_string().map(|s| s.chars().filter(|c| !c.is_control()).take(80).collect::<String>()).filter(|s| !s.is_empty())
}

thread_local! {
    /// The battery as the last event said: (level 0..1, charging).
    static BATTERY: RefCell<Option<(f64, bool)>> = const { RefCell::new(None) };
    /// `storage.estimate()`'s last answer: (usage, quota) in bytes.
    static STORAGE: RefCell<Option<(f64, f64)>> = const { RefCell::new(None) };
    static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The page now. The battery and storage are as the browser last said (it answers them later):
/// unknown in the first reading, known in the next, and [`on_change`] says when they come.
pub fn now() -> Device {
    let w = win::window();
    let nav: JsValue = w.navigator().into();
    ask_once();
    let mut d = Device { time_ms: Some(js_sys::Date::now() as i64), utc_offset_min: Some(-(js_sys::Date::new_0().get_timezone_offset() as i32)), ..Default::default() };
    let opts: JsValue = js_sys::Intl::DateTimeFormat::new(&Array::new(), &Object::new()).resolved_options().into();
    d.zone = text(get(&opts, "timeZone"));
    d.calendar = text(get(&opts, "calendar")).map(|c| if c == "gregorian" { "gregory".into() } else { c });
    d.digits = text(get(&opts, "numberingSystem"));
    let langs = get(&nav, "languages");
    d.languages = if Array::is_array(&langs) { Array::from(&langs).iter().filter_map(text).take(16).collect() } else { text(get(&nav, "language")).into_iter().collect() };
    d.online = get(&nav, "onLine").as_bool();
    d.net = match text(get(&get(&nav, "connection"), "type")).as_deref() {
        Some("wifi") => Some(Net::Wifi),
        Some("ethernet") => Some(Net::Wired),
        Some("cellular") => Some(Net::Cellular),
        Some("bluetooth" | "wimax" | "other" | "mixed") => Some(Net::Other),
        _ => None,
    };
    if let Some((level, charging)) = BATTERY.with(|b| *b.borrow()) {
        d.has_battery = Some(true);
        d.battery = Some((level * 100.0).round().clamp(0.0, 100.0) as u8);
        d.charging = Some(charging);
    }
    let screen = get(&w.clone().into(), "screen");
    if let (Some(sw), Some(sh)) = (get(&screen, "width").as_f64(), get(&screen, "height").as_f64()) {
        let (a, b) = (sw.round() as i32, sh.round() as i32);
        // An iPhone gives its screen upright whichever way it is held: turned as it is now.
        let landscape = matches("(orientation: landscape)").unwrap_or(a > b);
        if a > 0 && b > 0 {
            d.screen = Some(if landscape == (a > b) { (a, b) } else { (b, a) });
        }
    }
    d.pixel_ratio = Some(w.device_pixel_ratio() as f32).filter(|r| *r > 0.0);
    d.touch = get(&nav, "maxTouchPoints").as_f64().map(|n| n > 0.0);
    d.dark = matches("(prefers-color-scheme: dark)");
    d.reduce_motion = matches("(prefers-reduced-motion: reduce)");
    d.cores = get(&nav, "hardwareConcurrency").as_f64().filter(|n| *n >= 1.0).map(|n| n as u32);
    d.memory_gb = get(&nav, "deviceMemory").as_f64().filter(|n| *n > 0.0).map(|n| n as f32);
    if let Some((usage, quota)) = STORAGE.with(|s| *s.borrow()) {
        d.storage_used_mb = Some((usage / 1_048_576.0) as u64);
        d.storage_free_mb = Some(((quota - usage).max(0.0) / 1_048_576.0) as u64);
    }
    d.visible = text(get(&win::document().into(), "visibilityState")).map(|v| v != "hidden");
    d.installed = Some(installed());
    d.installable = Some(can_install());
    d
}

/// Whether the page runs as an installed app, not in a browser's tab.
pub fn installed() -> bool {
    ["(display-mode: standalone)", "(display-mode: fullscreen)", "(display-mode: minimal-ui)", "(display-mode: window-controls-overlay)"].iter().any(|q| matches(q) == Some(true))
        || get(&win::window().navigator().into(), "standalone").as_bool() == Some(true)
}

/// The battery and the storage asked of the browser once; their answers come later.
fn ask_once() {
    if ASKED.with(|a| a.replace(true)) {
        return;
    }
    let nav: JsValue = win::window().navigator().into();
    if let Ok(p) = call0(&nav, "getBattery").dyn_into::<Promise>() {
        let got = Closure::<dyn FnMut(JsValue)>::new(|b: JsValue| {
            let read = {
                let b = b.clone();
                move || {
                    let level = get(&b, "level").as_f64().unwrap_or(-1.0);
                    let charging = get(&b, "charging").as_bool().unwrap_or(false);
                    if (0.0..=1.0).contains(&level) {
                        BATTERY.with(|x| *x.borrow_mut() = Some((level, charging)));
                    }
                }
            };
            read();
            let again = Closure::<dyn FnMut()>::new(move || {
                read();
                check();
            });
            if let Ok(t) = b.dyn_into::<web_sys::EventTarget>() {
                for e in ["levelchange", "chargingchange"] {
                    let _ = t.add_event_listener_with_callback(e, again.as_ref().unchecked_ref());
                }
            }
            again.forget();
            check();
        });
        // A browser that refuses (a page not allowed to ask): unknown, nothing more.
        let refused = Closure::<dyn FnMut(JsValue)>::new(|_| {});
        let _ = p.then2(&got, &refused);
        got.forget();
        refused.forget();
    }
    estimate();
}

/// `storage.estimate()` asked again; its answer told to [`on_change`] when it moved.
fn estimate() {
    let storage = get(&win::window().navigator().into(), "storage");
    let Ok(p) = call0(&storage, "estimate").dyn_into::<Promise>() else { return };
    let got = Closure::once(|e: JsValue| {
        if let (Some(u), Some(q)) = (get(&e, "usage").as_f64(), get(&e, "quota").as_f64()) {
            STORAGE.with(|s| *s.borrow_mut() = Some((u, q)));
            check();
        }
    });
    let refused = Closure::once(|_: JsValue| {});
    let _ = p.then2(&got, &refused);
    got.forget();
    refused.forget();
}

type Heard = Box<dyn FnMut(&Device, &[What])>;

thread_local! {
    static HEARD: RefCell<Vec<Heard>> = RefCell::new(Vec::new());
    static LAST: RefCell<Option<Device>> = const { RefCell::new(None) };
    static LISTENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How often the page is read again besides the browser's events, for what it tells no event
/// of (the time zone, the storage): a minute.
pub const EVERY_MS: i32 = 60_000;

/// `f` called when the machine changes: the new reading and what changed (online or offline,
/// the battery, the screen turned, dark or light, the tab shown or hidden, installed...).
pub fn on_change(f: impl FnMut(&Device, &[What]) + 'static) {
    HEARD.with(|h| h.borrow_mut().push(Box::new(f)));
    LAST.with(|l| {
        if l.borrow().is_none() {
            *l.borrow_mut() = Some(now());
        }
    });
    listen();
}

/// Every `on_change` let go of.
pub fn stop_watching() {
    HEARD.with(|h| h.borrow_mut().clear());
}

/// The browser's events that may change a value, each listened to once for the page's life.
fn listen() {
    if LISTENING.with(|l| l.replace(true)) {
        return;
    }
    let w = win::window();
    let on = Closure::<dyn FnMut()>::new(check);
    let f: &Function = on.as_ref().unchecked_ref();
    for e in ["online", "offline", "resize", "orientationchange", "languagechange", "appinstalled", "phai-install"] {
        let _ = w.add_event_listener_with_callback(e, f);
    }
    let _ = win::document().add_event_listener_with_callback("visibilitychange", f);
    for q in ["(prefers-color-scheme: dark)", "(prefers-reduced-motion: reduce)", "(display-mode: standalone)", "(orientation: landscape)"] {
        if let Ok(Some(m)) = w.match_media(q) {
            let _ = m.add_event_listener_with_callback("change", f);
        }
    }
    let conn = get(&w.navigator().into(), "connection");
    if let Ok(t) = conn.dyn_into::<web_sys::EventTarget>() {
        let _ = t.add_event_listener_with_callback("change", f);
    }
    on.forget();
    let tick = Closure::<dyn FnMut()>::new(|| {
        estimate();
        check();
    });
    let _ = w.set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), EVERY_MS);
    tick.forget();
}

/// Read again; those listening told what changed, if anything did.
fn check() {
    if HEARD.with(|h| h.borrow().is_empty()) {
        return;
    }
    let new = now();
    let what = LAST.with(|l| l.borrow().as_ref().map(|old| changes(old, &new)).unwrap_or_default());
    LAST.with(|l| *l.borrow_mut() = Some(new.clone()));
    if what.is_empty() {
        return;
    }
    // The page shown again: the storage may have moved while it was not.
    if what.contains(&What::Visible) && new.visible == Some(true) {
        estimate();
    }
    let mut list = HEARD.with(|h| std::mem::take(&mut *h.borrow_mut()));
    for f in list.iter_mut() {
        f(&new, &what);
    }
    HEARD.with(|h| {
        let mut h = h.borrow_mut();
        list.append(&mut h);
        *h = list;
    });
}
