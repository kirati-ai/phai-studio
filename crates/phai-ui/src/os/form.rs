//! What the code Studio writes (`os/<form>_ui.rs`) calls: a window, its controls where the form
//! puts them, what each does when used - the same calls as phai-web's, so one writer serves both.
//! Here they are kept in this thread's [`World`] and drawn by phai-surface when the window runs.

use std::cell::RefCell;
use std::collections::HashMap;

use phai_surface::Live;

use crate::os::win::HWND;

/// What a dialog answers - WinForms' DialogResult.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DialogResult {
    #[default]
    None,
    Ok,
    Cancel,
    Yes,
    No,
    Retry,
    Abort,
    Ignore,
}

/// The buttons of a [`message_box`] - WinForms' MessageBoxButtons, as on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageBoxButtons {
    Ok,
    OkCancel,
    YesNo,
    YesNoCancel,
    RetryCancel,
    AbortRetryIgnore,
}

/// The picture of a [`message_box`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageBoxIcon {
    None,
    Information,
    Warning,
    Error,
    Question,
}

/// Where a control goes in its window, in the designer's pixels, and what it holds on to.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// `left`, `top`, `right`, `bottom` - the edges it keeps its distance to; `all`.
    pub anchor: &'static str,
    /// `top`, `bottom`, `left`, `right`, `fill` or `none`.
    pub dock: &'static str,
    /// The window's size in the designer, which the distances are measured in.
    pub within: (i32, i32),
    /// Where it goes when the window stacks on a narrow screen (PhoneOrder): `read`, `first`,
    /// `last` - the same field as on the web; a window on Phai OS does not stack yet.
    pub phone: &'static str,
}

/// A control as the form made it.
pub(crate) struct Ctl {
    /// The window it is in (its handle); 0 for a window itself.
    pub window: u32,
    /// The form's kind (`button`, `edit`...): `form` and `area` for a window and its inside.
    pub kind: String,
    pub id: String,
    pub class: String,
    pub text: String,
    pub place: Place,
    /// A progress bar's or slider's range.
    pub range: (i32, i32),
    /// A round choice's group: the form's name and its number.
    pub group: Option<(String, i32)>,
    pub read_only: bool,
    pub max_length: Option<usize>,
    /// A text box's hint, shown while it is empty.
    pub hint: String,
}

type Handler = Box<dyn FnMut()>;

pub(crate) struct TimerState {
    pub ms: u32,
    pub running: bool,
    pub next: std::time::Instant,
    pub tick: Option<Handler>,
}

/// Every window and control of this thread, what they hold and what they do.
#[derive(Default)]
pub(crate) struct World {
    /// Handle `n` is `ctls[n - 1]`.
    pub ctls: Vec<Ctl>,
    /// What changes while the form is shown. `None` while the window has it (phai-app's
    /// `Program`); it is lent back here whenever the program's code runs.
    pub live: Option<Live>,
    /// (control, event) - "click", "change", "input" - and what runs.
    pub handlers: HashMap<(u32, String), Option<Handler>>,
    pub timers: Vec<TimerState>,
    /// Run once the window is on the screen.
    pub after_shown: Vec<Box<dyn FnOnce()>>,
    /// The main window is to close.
    pub quit: bool,
}

thread_local! {
    pub(crate) static WORLD: RefCell<World> = RefCell::new(World { live: Some(Live::default()), ..Default::default() });
}

/// The control `h` names: (kind, id), if there is one.
pub(crate) fn ctl_of(h: HWND) -> Option<(String, String)> {
    WORLD.with(|w| w.borrow().ctls.get((h.0 as usize).wrapping_sub(1)).map(|c| (c.kind.clone(), c.id.clone())))
}

/// Something of control `h`'s own.
pub(crate) fn with_ctl<R>(h: HWND, f: impl FnOnce(&mut Ctl) -> R) -> Option<R> {
    WORLD.with(|w| w.borrow_mut().ctls.get_mut((h.0 as usize).wrapping_sub(1)).map(f))
}

/// The handle of the control of window `window` (or any) with `id`.
pub(crate) fn handle_of(id: &str) -> Option<HWND> {
    WORLD.with(|w| w.borrow().ctls.iter().position(|c| c.id == id && c.window != 0).map(|i| HWND(i as u32 + 1)))
}

/// What is shown now, to read or change. The program's code runs only while the window has lent
/// it back (see `host`), so it is here; if not (a thread with no window), a fresh one is made.
pub(crate) fn with_live<R>(f: impl FnOnce(&mut Live) -> R) -> R {
    WORLD.with(|w| {
        let mut w = w.borrow_mut();
        f(w.live.get_or_insert_with(Live::default))
    })
}

/// Before the first window: nothing to do here (the page's style sheet on the web).
pub fn start() {}

/// A window: its handle and the handle of its inside, where its controls go.
pub fn window(name: &str, title: &str, size: (i32, i32), _main: bool) -> (HWND, HWND) {
    let place = Place { x: 0, y: 0, w: size.0, h: size.1, anchor: "", dock: "none", within: size, phone: "read" };
    let make = |kind: &str, window: u32| Ctl { window, kind: kind.into(), id: name.into(), class: String::new(), text: title.into(), place, range: (0, 100), group: None, read_only: false, max_length: None, hint: String::new() };
    WORLD.with(|w| {
        let mut w = w.borrow_mut();
        w.ctls.push(make("form", 0));
        let hwnd = HWND(w.ctls.len() as u32);
        w.ctls.push(make("area", 0));
        (hwnd, HWND(w.ctls.len() as u32))
    })
}

/// A narrow screen stacks a web page's controls; a window here keeps the form's places.
pub fn stack_when_narrow(_area: HWND) {}

/// A control of `kind` in the window whose inside is `area`, at `p`.
pub fn control(area: HWND, kind: &str, id: &str, class: &str, text: &str, p: Place) -> HWND {
    let window = HWND(area.0.saturating_sub(1));
    let h = WORLD.with(|w| {
        let mut w = w.borrow_mut();
        w.ctls.push(Ctl { window: window.0, kind: kind.into(), id: id.into(), class: class.into(), text: text.into(), place: p, range: (0, 100), group: None, read_only: false, max_length: None, hint: String::new() });
        HWND(w.ctls.len() as u32)
    });
    with_live(|l| match kind {
        "edit" | "textarea" | "richtext" | "masked" | "number" => {
            l.edits.insert(id.to_string(), phai_surface::Edit::new(text));
        }
        "list" | "listbox" | "checkedlist" => {
            l.lists.insert(id.to_string(), phai_surface::List::new(Vec::new()));
        }
        "combo" => {
            l.combos.entry(id.to_string()).or_default();
            l.set_text(id, text);
        }
        _ => l.set_text(id, text),
    });
    h
}

/// A list's or combo's lines.
pub fn set_items(h: HWND, items: &[&str]) {
    let Some((kind, id)) = ctl_of(h) else { return };
    with_live(|l| {
        if kind == "combo" {
            l.set_items(&id, items.iter().map(|s| s.to_string()).collect());
        } else {
            l.lists.insert(id.clone(), phai_surface::List::new(rows(items)));
        }
    });
}

/// Rows of a list from its lines.
pub(crate) fn rows(items: &[&str]) -> Vec<phai_surface::Row> {
    items.iter().enumerate().map(|(i, s)| phai_surface::Row::new(i.to_string(), *s)).collect()
}

/// The hint a text box shows while it is empty (PlaceholderText).
pub fn set_placeholder(h: HWND, hint: &str) {
    with_ctl(h, |c| c.hint = hint.to_string());
}

/// Many lines chosen at once: Ctrl and Shift choose more in every list here.
pub fn set_multi(_h: HWND) {}

/// A text box whose letters are dots.
pub fn set_password(h: HWND) {
    with_ctl(h, |c| c.class = format!("{} password", c.class).trim().to_string());
}

/// A round choice of group `group` in form `window`: choosing it takes the choice from the others.
pub fn set_radio_group(h: HWND, window: &str, group: i32) {
    with_ctl(h, |c| c.group = Some((window.to_string(), group)));
}

/// A check box or round choice on or off (the others of its group off).
pub fn set_checked(h: HWND, on: bool) {
    let Some((_, id)) = ctl_of(h) else { return };
    let others: Vec<String> = if on { group_of(h).into_iter().filter(|o| *o != id).collect() } else { Vec::new() };
    with_live(|l| {
        if on {
            l.checked.insert(id.clone());
        } else {
            l.checked.remove(&id);
        }
        for o in &others {
            l.checked.remove(o);
        }
    });
}

/// The ids of the round choices in `h`'s group (none when it has no group).
pub(crate) fn group_of(h: HWND) -> Vec<String> {
    WORLD.with(|w| {
        let w = w.borrow();
        let Some(g) = w.ctls.get((h.0 as usize).wrapping_sub(1)).and_then(|c| c.group.clone()) else { return Vec::new() };
        w.ctls.iter().filter(|c| c.group.as_ref() == Some(&g)).map(|c| c.id.clone()).collect()
    })
}

/// A progress bar's or slider's range.
pub fn set_range(h: HWND, min: i32, max: i32) {
    with_ctl(h, |c| c.range = (min, max.max(min)));
}

/// Tabs come in step ล2 (phai-surface's tabs).
pub fn set_tabs(_h: HWND, _area: HWND, _tabs: &[&str]) {}

/// Runs `f` when control `h` has `event`: `click` (a button, a check box, a round choice), `change`
/// (a combo's or a list's choice, a check box turned), `input` (words typed in a text box).
pub fn on(h: HWND, event: &str, f: impl FnMut() + 'static) {
    WORLD.with(|w| {
        w.borrow_mut().handlers.insert((h.0, event.to_string()), Some(Box::new(f)));
    });
}

/// Runs what `h` does on `event`, if anything (and nothing else of the program is running).
pub(crate) fn fire(h: HWND, event: &str) -> bool {
    let key = (h.0, event.to_string());
    let Some(mut f) = WORLD.with(|w| w.borrow_mut().handlers.get_mut(&key).and_then(Option::take)) else { return false };
    f();
    WORLD.with(|w| {
        if let Some(slot) = w.borrow_mut().handlers.get_mut(&key) {
            if slot.is_none() {
                *slot = Some(f);
            }
        }
    });
    true
}

/// Runs `f` once the window is on the screen (Shown).
pub fn after_shown(f: impl FnOnce() + 'static) {
    WORLD.with(|w| w.borrow_mut().after_shown.push(Box::new(f)));
}

/// A timer that calls `f` every `ms` milliseconds while it runs.
pub fn timer(ms: u32, on: bool, f: impl FnMut() + 'static) -> crate::os::ctl::Timer {
    let t = WORLD.with(|w| {
        let mut w = w.borrow_mut();
        w.timers.push(TimerState { ms: ms.max(1), running: false, next: std::time::Instant::now(), tick: Some(Box::new(f)) });
        crate::os::ctl::Timer(w.timers.len() - 1)
    });
    if on {
        t.start();
    }
    t
}

/// Closes window `root`: the main window closes and the program ends.
pub fn close(_root: HWND) {
    quit();
}

/// The main window is to close.
pub(crate) fn quit() {
    WORLD.with(|w| w.borrow_mut().quit = true);
}

/// The words of a message box's buttons, and what each answers: the last is the main one.
pub(crate) fn answers(buttons: MessageBoxButtons) -> Vec<(DialogResult, &'static str)> {
    use DialogResult as D;
    match buttons {
        MessageBoxButtons::Ok => vec![(D::Ok, "OK")],
        MessageBoxButtons::OkCancel => vec![(D::Cancel, "Cancel"), (D::Ok, "OK")],
        MessageBoxButtons::YesNo => vec![(D::No, "No"), (D::Yes, "Yes")],
        MessageBoxButtons::YesNoCancel => vec![(D::Cancel, "Cancel"), (D::No, "No"), (D::Yes, "Yes")],
        MessageBoxButtons::RetryCancel => vec![(D::Cancel, "Cancel"), (D::Retry, "Retry")],
        MessageBoxButtons::AbortRetryIgnore => vec![(D::Ignore, "Ignore"), (D::Retry, "Retry"), (D::Abort, "Abort")],
    }
}

/// A notice or a question over the window (phai-surface's dialog). It does not wait: OK alone
/// answers `Ok` at once; a question answers `None` now, and waiting for the person's answer
/// comes in step ล2 (phai-app's window running while it waits).
pub fn message_box<O>(_owner: O, text: &str, caption: &str, buttons: MessageBoxButtons, _icon: MessageBoxIcon) -> DialogResult {
    let list = answers(buttons);
    let cancel = list.iter().position(|(r, _)| matches!(r, DialogResult::Cancel | DialogResult::No | DialogResult::Ignore)).or(Some(0));
    let d = phai_surface::Dialog {
        title: caption.to_string(),
        message: text.to_string(),
        buttons: list.iter().map(|(r, w)| (format!("{r:?}"), crate::text::t(w).to_string())).collect(),
        cancel,
        ..Default::default()
    };
    with_live(|l| l.dialog = Some(d));
    if buttons == MessageBoxButtons::Ok {
        DialogResult::Ok
    } else {
        DialogResult::None
    }
}

/// Words asked for - VB's InputBox. Comes with the dialog that waits (step ล2): `None` now.
pub fn input_box(_prompt: &str, _default: &str) -> Option<String> {
    None
}

/// The form's pages: a control on page `page` of tabs `tabs` (step ล2).
pub fn set_page(_h: HWND, _tabs: &str, _page: usize) {}

/// Runs the window made last until it closes - phai-app's window, on Phai Desktop a Wayland
/// client; on Windows a window of its own.
pub fn run() {
    crate::os::host::run();
}
