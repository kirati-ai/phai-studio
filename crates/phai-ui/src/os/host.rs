//! The window: the controls the form made become a `phai_surface::Form`, run by phai-app as a
//! `Program`. Whenever the program's code is to run (a click, words typed, a timer), the window
//! lends what it shows (`Live`) back to the world the controls' methods read and change, then
//! takes it again to draw.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use phai_surface::{Control, Form, Kind, Live};

use crate::os::form::{fire, group_of, handle_of, Ctl, WORLD};
use crate::os::win::HWND;

/// The kind phai-surface draws for a form's kind, and a class it adds; none: not drawn here yet.
pub(crate) fn surface_kind(kind: &str) -> Option<(Kind, &'static str)> {
    Some(match kind {
        "label" | "link" => (Kind::Label, ""),
        "statusbar" => (Kind::Label, "dim"),
        "button" => (Kind::Button, ""),
        "edit" | "masked" | "number" => (Kind::Edit, ""),
        "textarea" | "richtext" => (Kind::Text, ""),
        "checkbox" | "radio" => (Kind::Check, ""),
        "listbox" | "checkedlist" => (Kind::List, ""),
        // ListView: a grid that cannot be changed ([`crate::os::grid`])
        "list" => (Kind::List, ""),
        // WebBrowser: its words say no page is shown here yet
        "browser" => (Kind::Label, "dim"),
        "combo" => (Kind::Combo, ""),
        "group" => (Kind::Panel, "card"),
        "panel" | "flow" | "table" => (Kind::Panel, ""),
        "progress" => (Kind::Progress, ""),
        "slider" => (Kind::Slider, ""),
        "picture" => (Kind::Picture, ""),
        "tabs" => (Kind::Tabs, "pages"),
        // DataGridView: the list's details view ([`crate::os::grid`])
        "grid" => (Kind::List, ""),
        // TreeView: the same, with no header, its rows indented ([`crate::os::tree`])
        "tree" => (Kind::List, ""),
        // SplitContainer: a panel whose bar is dragged, its panes' controls laid out in them
        "split" => (Kind::Panel, "split"),
        _ => return None,
    })
}

/// The anchor bits phai-surface keeps (left 1, top 2, right 4, bottom 8) from the form's words;
/// none written: left and top, as WinForms.
pub(crate) fn anchor_bits(words: &str) -> u8 {
    let mut bits = 0;
    for w in words.split([' ', ',', '|']).filter(|w| !w.is_empty()) {
        bits |= match w.to_ascii_lowercase().as_str() {
            "left" => 1,
            "top" => 2,
            "right" => 4,
            "bottom" => 8,
            "all" => 15,
            _ => 0,
        };
    }
    if bits == 0 {
        3
    } else {
        bits
    }
}

/// Each control's bounds and anchor in a window `size` big: docked ones take their edge of what
/// is left, in the order made, and `fill` takes the rest after them (as WinForms lays them out).
pub(crate) fn places(ctls: &[&Ctl], size: (i32, i32)) -> Vec<([i32; 4], u8)> {
    let mut rest = [0, 0, size.0, size.1];
    let mut out: Vec<([i32; 4], u8)> = ctls.iter().map(|c| ([c.place.x, c.place.y, c.place.w, c.place.h], anchor_bits(c.place.anchor))).collect();
    // the toolbar takes the top edge first, as Windows' docked toolbar: what docks or fills is under it
    let order = ctls.iter().enumerate().filter(|(_, c)| c.kind == "toolbar").chain(ctls.iter().enumerate().filter(|(_, c)| c.kind != "toolbar"));
    for (i, c) in order {
        let (w, h) = (c.place.w.max(0), c.place.h.max(0));
        let [x, y, rw, rh] = rest;
        out[i] = match c.place.dock {
            "top" => {
                rest = [x, y + h, rw, (rh - h).max(0)];
                ([x, y, rw, h], 1 | 2 | 4)
            }
            "bottom" => {
                rest = [x, y, rw, (rh - h).max(0)];
                ([x, y + rh - h, rw, h], 1 | 4 | 8)
            }
            "left" => {
                rest = [x + w, y, (rw - w).max(0), rh];
                ([x, y, w, rh], 1 | 2 | 8)
            }
            "right" => {
                rest = [x, y, (rw - w).max(0), rh];
                ([x + rw - w, y, w, rh], 2 | 4 | 8)
            }
            _ => continue,
        };
    }
    for (i, c) in ctls.iter().enumerate() {
        if c.place.dock == "fill" {
            out[i] = (rest, 15);
        }
    }
    out
}

/// About how wide `words` are on a toolbar button: 8 pixels a letter, Thai's marks above and below none.
fn words_width(words: &str) -> i32 {
    let mark = |c: &char| matches!(*c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E);
    words.chars().filter(|c| !mark(c)).count() as i32 * 8
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// The first window's form, made once from its controls (it lives as long as the program): its menu bar
/// across its top when it has one ([`crate::os::menu::BAR_H`] tall, the controls under it).
pub(crate) fn build() -> (&'static Form<'static>, String) {
    let bar = main_window().and_then(crate::os::menu::bar);
    WORLD.with(|w| {
        let w = w.borrow();
        let Some(win) = w.ctls.iter().position(|c| c.kind == "form") else {
            return (&*Box::leak(Box::new(Form { name: "", title: "", size: [400, 300], controls: &[] })), String::new());
        };
        let window = &w.ctls[win];
        let size = (window.place.w, window.place.h);
        let top = if bar.is_some() { crate::os::menu::BAR_H } else { 0 };
        let tools = main_window().map(crate::os::menu::tools).unwrap_or_default();
        // the toolbar is in the layout (it takes its room) and drawn as its buttons below
        let mine: Vec<&Ctl> = w.ctls.iter().filter(|c| c.window == win as u32 + 1 && (surface_kind(&c.kind).is_some() || c.kind == "toolbar")).collect();
        let at = places(&mine, size);
        let (mine, at): (Vec<&Ctl>, Vec<([i32; 4], u8)>) = mine.into_iter().zip(at).filter(|(c, _)| c.kind != "toolbar").unzip();
        let mut controls: Vec<Control<'static>> = Vec::new();
        if let Some(bar) = &bar {
            // `m0 | ไฟล์`: each title's name (what `menu_named` is asked) and its words
            let titles: Vec<String> = bar.iter().map(|(name, words, _)| format!("{name} | {}", words.replace('\n', " "))).collect();
            controls.push(Control { kind: Kind::Panel, id: MENU_BAR, text: leak(&titles.join("\n")), bounds: [0, 0, size.0, top], anchor: 1 | 2 | 4, class: "menubar", image: "", font_size: 0, bold: false, on_click: "" });
        }
        // the toolbar: a row of flat buttons under the bar, over the controls' area's top (Windows' docked
        // toolbar), each its icon (its words when Phai has no icon like its glyph)
        let mut x = 4;
        let mut row = Vec::new();
        for t in &tools {
            let icon = crate::os::menu::icon_of(t.glyph);
            let words = crate::os::menu::plain(t.label);
            let w = if icon.is_some() { 30 } else { 20 + words_width(&words) };
            let id = leak(&format!("{}{}", crate::os::menu::TOOL, t.id));
            let (text, image, class) = match icon {
                Some(i) => ("", i, "flat tool colour"),
                None => (leak(&words), "", "flat tool"),
            };
            row.push(Control { kind: Kind::Button, id, text, bounds: [x, top + 2, w, crate::os::menu::TOOL_H - 4], anchor: 1 | 2, class, image, font_size: 0, bold: false, on_click: "" });
            x += w + 2;
        }
        controls.extend(mine.iter().zip(at).map(|(c, (bounds, anchor))| {
            let (kind, extra) = surface_kind(&c.kind).unwrap_or((Kind::Label, ""));
            // a status bar's words a little in from its edges, as Windows' are
            let bounds = if c.kind == "statusbar" { [bounds[0] + 8, bounds[1], (bounds[2] - 16).max(0), bounds[3]] } else { bounds };
            let bounds = [bounds[0], bounds[1] + top, bounds[2], bounds[3]];
            let class = format!("{} {extra}", c.class);
            // a text box's words are what is typed (Live); the form's are its hint
            let text = if matches!(kind, Kind::Edit | Kind::Text) { c.hint.as_str() } else { c.text.as_str() };
            Control { kind, id: leak(&c.id), text: leak(text), bounds, anchor, class: leak(class.trim()), image: "", font_size: 0, bold: false, on_click: "" }
        }));
        // a split docked elsewhere than it was designed (under the toolbar, beside a docked panel): the
        // controls in its panes, placed as designed, go with it, as they do on Windows inside its panes
        if let Some(live) = &w.live {
            let design: std::collections::HashMap<&str, (i32, i32)> = mine.iter().map(|c| (c.id.as_str(), (c.place.x, c.place.y + top))).collect();
            let mut shift: std::collections::HashMap<String, (i32, i32)> = std::collections::HashMap::new();
            for c in &controls {
                let (Some(s), Some(&(x, y))) = (live.splits.get(c.id), design.get(c.id)) else { continue };
                let d = (c.bounds[0] - x, c.bounds[1] - y);
                if d != (0, 0) {
                    for m in s.first.iter().chain(&s.second) {
                        let e = shift.entry(m.clone()).or_default();
                        *e = (e.0 + d.0, e.1 + d.1);
                    }
                }
            }
            for c in controls.iter_mut() {
                if let Some(&(dx, dy)) = shift.get(c.id) {
                    c.bounds[0] += dx;
                    c.bounds[1] += dy;
                }
            }
        }
        // the toolbar over the controls: drawn last, it is what a click there reaches
        controls.extend(row);
        let form = Form { name: leak(&window.id), title: leak(&window.text), size: [size.0, size.1 + top], controls: Box::leak(controls.into_boxed_slice()) };
        (&*Box::leak(Box::new(form)), window.text.clone())
    })
}

/// The id of the menu bar's panel on a window with menus.
pub const MENU_BAR: &str = "__menubar";

/// The main window's handle (the first made).
pub(crate) fn main_window() -> Option<HWND> {
    WORLD.with(|w| w.borrow().ctls.iter().position(|c| c.kind == "form").map(|i| HWND(i as u32 + 1)))
}

/// A menu bar's titles: each its name, its words and its rows.
type Bar = Vec<(String, String, Vec<phai_surface::MenuItem>)>;

/// What happened in the window, for the program's code to hear ([`serve`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Ev {
    /// Words typed in a text box.
    Typed(String),
    /// A control clicked (a button, a check box phai-app has turned already, a round choice, a combo).
    Clicked(String),
    /// A list's choice changed.
    Chose(String),
    /// Tab `1` of tab control `0` clicked.
    Tab(String, usize),
    /// Many times a second: what was to run once shown, the timers due.
    Tick,
    /// A row of an open menu chosen: its id.
    Menu(String),
    /// The right button pressed at (x, y), on a control (its id) or none.
    Context(Option<String>, i32, i32),
    /// A part of a list clicked that is not a row (a heading, a tree's ▸).
    Part(String, phai_surface::ListHit),
    /// Row `1` of list `0` double-clicked, in column `2` (a details view's, among those shown).
    Open(String, usize, Option<usize>),
    /// A split container's bar dragged somewhere else (SplitterMoved).
    SplitMoved(String),
    /// A box the window opened for the program answered, not waited on (a grid's cell editor): its
    /// button's id and the words typed.
    Answered(String, String),
}

/// What the program's code did with an [`Ev`].
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Did {
    /// A menu opened (a context menu: `live.menu`).
    pub opened: bool,
    /// The menu bar's rows, when they changed.
    pub bar: Option<Bar>,
    /// Something ran: draw again.
    pub ran: bool,
    /// A timer runs: come back soon.
    pub busy: bool,
    /// The main window is to close.
    pub quit: bool,
}

/// Runs what the program does when `ev` happens, with what the window shows lent to the world
/// (`WORLD.live`): the controls' methods read and change it.
pub(crate) fn serve(ev: Ev) -> Did {
    let mut ran = true;
    let mut opened = false;
    match ev {
        Ev::Typed(id) => {
            if let Some(h) = handle_of(&id) {
                fire(h, "input");
            }
        }
        Ev::Clicked(id) => match (id.strip_prefix(crate::os::menu::TOOL), main_window()) {
            (Some(tool), Some(main)) => crate::os::menu::tool_clicked(main, tool),
            _ => clicked(&id),
        },
        Ev::Chose(id) => {
            if let Some(h) = handle_of(&id) {
                if crate::os::form::ctl_of(h).is_some_and(|c| c.0 == "list") {
                    // a ListView's row chosen: its SelectedIndexChanged, the form's on_select (`click`)
                    fire(h, "click");
                } else if crate::os::form::ctl_of(h).is_some_and(|c| c.0 == "grid") {
                    // a grid's SelectionChanged; its detail grids follow the row chosen
                    crate::os::grid::follow_master(h);
                    fire(h, "select");
                } else if crate::os::tree::is_tree(h) {
                    crate::os::tree::chosen(h);
                } else {
                    fire(h, "change");
                }
            }
        }
        Ev::Part(id, hit) => match (handle_of(&id), hit) {
            (Some(h), phai_surface::ListHit::Head(k)) if crate::os::form::ctl_of(h).is_some_and(|c| c.0 == "grid") => {
                crate::os::grid::heading_clicked(h, k);
            }
            // a tree's ▸ or ▾
            (Some(h), phai_surface::ListHit::Fold(i)) if crate::os::tree::is_tree(h) => crate::os::tree::toggle_row(h, i),
            _ => {}
        },
        Ev::Open(id, row, col) => {
            // a tree's node double-clicked: opened or closed
            if let Some(h) = handle_of(&id).filter(|h| crate::os::tree::is_tree(*h)) {
                crate::os::tree::toggle_row(h, row);
            }
            if let Some(h) = handle_of(&id).filter(|h| crate::os::form::ctl_of(*h).is_some_and(|c| c.0 == "grid")) {
                // a grid's cell: its box opens over the window (unless it may not be changed)
                if let Some(d) = col.and_then(|k| crate::os::grid::cell_editor(h, row, k)) {
                    opened = true;
                    crate::os::form::with_live(|l| l.dialog = Some(d));
                }
            }
        }
        Ev::SplitMoved(id) => {
            if let Some(h) = handle_of(&id) {
                fire(h, "change");
            }
        }
        Ev::Answered(button, words) => {
            if let Some((h, row, col)) = crate::os::grid::cell_answer(&button) {
                crate::os::grid::cell_edited(h, row, col, &words);
            }
        }
        Ev::Tab(id, i) => {
            if let Some(h) = handle_of(&id) {
                let was = crate::os::form::with_live(|l| l.tabs.get(&id).map(|t| t.shown));
                if was != Some(i) && crate::os::form::select_page(&id, i) {
                    fire(h, "click");
                }
            }
        }
        Ev::Tick => ran = tick(),
        Ev::Menu(id) => {
            if let Some(main) = main_window() {
                crate::os::menu::chosen(main, &id);
            }
        }
        Ev::Context(on, x, y) => {
            let target = on.as_deref().and_then(handle_of);
            let menu = target.and_then(|t| crate::os::menu::open_context(t, x, y));
            opened = menu.is_some();
            if opened {
                crate::os::form::with_live(|l| l.menu = menu);
            }
        }
    }
    let busy = WORLD.with(|w| w.borrow().timers.iter().any(|t| t.running)) || crate::os::invoke::waiting();
    let quit = WORLD.with(|w| std::mem::take(&mut w.borrow_mut().quit));
    let bar = main_window().and_then(crate::os::menu::bar_if_changed);
    Did { ran, busy, quit, opened, bar }
}

/// A click on control `id`, as phai-app gives it.
fn clicked(id: &str) {
    let Some(h) = handle_of(id) else { return };
    let Some(kind) = crate::os::form::ctl_of(h).map(|c| c.0) else { return };
    if crate::os::form::with_live(|l| l.off.contains(id)) {
        return;
    }
    match kind.as_str() {
        "radio" => {
            // a round choice stays chosen when clicked again, and takes it from its group
            let group = group_of(h);
            crate::os::form::with_live(|l| {
                for o in &group {
                    l.checked.remove(o);
                }
                l.checked.insert(id.to_string());
            });
            fire(h, "click");
            fire(h, "change");
        }
        "checkbox" => {
            fire(h, "click");
            fire(h, "change");
        }
        "combo" => {
            fire(h, "change");
        }
        _ => {
            fire(h, "click");
        }
    }
}

/// What was to run once the window is shown, then the timers due; true when anything ran.
fn tick() -> bool {
    // work other threads handed the window (begin_invoke), in its order
    let mut ran = crate::os::invoke::run_waiting();
    let after: Vec<Box<dyn FnOnce()>> = WORLD.with(|w| std::mem::take(&mut w.borrow_mut().after_shown));
    if !after.is_empty() {
        after.into_iter().for_each(|f| f());
        ran = true;
    }
    let now = std::time::Instant::now();
    let due: Vec<usize> = WORLD.with(|w| {
        let mut w = w.borrow_mut();
        let mut due = Vec::new();
        for (i, t) in w.timers.iter_mut().enumerate() {
            if t.running && t.next <= now {
                // the next tick from now: a slow tick does not make many at once after it
                t.next = now + std::time::Duration::from_millis(t.ms as u64);
                due.push(i);
            }
        }
        due
    });
    for i in due {
        let Some(mut f) = WORLD.with(|w| w.borrow_mut().timers.get_mut(i).and_then(|t| t.tick.take())) else { continue };
        f();
        WORLD.with(|w| {
            if let Some(t) = w.borrow_mut().timers.get_mut(i) {
                t.tick.get_or_insert(f);
            }
        });
        ran = true;
    }
    ran
}

/// A form shown by phai-app: the window's program (made by `form::run`; a test makes its own
/// with [`Os::new`] after the form's `create`, and clicks and types into it as phai-app does).
pub struct Os {
    form: &'static Form<'static>,
    live: Live,
    /// A timer runs (the program's side said so last).
    busy: bool,
    /// The main window is to close.
    quit: bool,
    /// The menu bar's titles and rows, as the program's side last said.
    bar: Bar,
    /// Where the program's code runs: here, or on the program's own thread ([`run_with`]).
    link: Option<Link>,
    /// The folders of the window open to find a file or folder in, looked through here.
    folders: Option<Box<phai_surface::folders::Folders>>,
}

/// The window's end of the program's thread ([`run_with`]): what happened goes there with what the
/// window shows, and comes back with what the program did to it.
struct Link {
    to: Sender<Req>,
    from: Receiver<Resp>,
    /// The program waits for the open dialog's answer (`message_box` with Yes and No): nothing else
    /// of its code runs until the answer is given.
    waiting: bool,
}

/// What the window sends the program's thread.
enum Req {
    /// Something happened.
    Ev(Ev, Live),
    /// The dialog the program waits on answered: its button's id and the dialog as it was closed.
    Answer(String, Box<phai_surface::Dialog>, Live),
}

/// What the program's thread answers.
enum Resp {
    /// It ran what happened.
    Done(Did, Live),
    /// Its code waits on the dialog it opened (`live.dialog`) for the answer; a window to find a file or
    /// folder in is looked through by the window itself, with this.
    Wait(Live, Option<Box<phai_surface::folders::Folders>>),
}

/// The program's thread's end of the link to its window, while the window runs on its own thread.
struct Back {
    to: Sender<Resp>,
    from: Rc<Receiver<Req>>,
}

thread_local! {
    static BACK: RefCell<Option<Back>> = const { RefCell::new(None) };
}

/// Runs `f` with the window the form made last, on a thread of its own, while this thread (the
/// program's, where its form was made) runs the program's code each time something happens: so the
/// program's code may wait for an answer ([`wait_for_answer`]: `message_box` with Yes and No,
/// `input_box`), the window going on meanwhile, as on Windows. Returns what `f` returns once it has
/// ended and the program's side has done the last of its work; a panic in `f` goes on here.
pub fn run_with<R: Send + 'static>(f: impl FnOnce(&mut Os) -> R + Send + 'static) -> R {
    let mut os = Os::new();
    let (to_prog, from_ui) = mpsc::channel::<Req>();
    let (to_ui, from_prog) = mpsc::channel::<Resp>();
    os.link = Some(Link { to: to_prog, from: from_prog, waiting: false });
    BACK.with(|b| *b.borrow_mut() = Some(Back { to: to_ui, from: Rc::new(from_ui) }));
    let window = std::thread::Builder::new().name("phai-window".into()).spawn(move || f(&mut os));
    let window = match window {
        Ok(w) => w,
        Err(e) => {
            BACK.with(|b| b.borrow_mut().take());
            panic!("phai-ui: no thread for the window: {e}");
        }
    };
    // the program's side: what happens, until the window has gone (its end of the link dropped)
    while let Some(req) = BACK.with(|b| b.borrow().as_ref().map(|b| b.from.clone())).and_then(|r| r.recv().ok()) {
        let resp = match req {
            Req::Ev(ev, live) => {
                WORLD.with(|w| w.borrow_mut().live = Some(live));
                let did = serve(ev);
                Resp::Done(did, take_live())
            }
            // an answer nothing waits for (the program's code already gave up on it): kept as shown
            Req::Answer(_, _, live) => Resp::Done(Did::default(), live),
        };
        if BACK.with(|b| b.borrow().as_ref().map(|b| b.to.send(resp).is_ok())) != Some(true) {
            break;
        }
    }
    BACK.with(|b| b.borrow_mut().take());
    match window.join() {
        Ok(r) => r,
        Err(e) => std::panic::resume_unwind(e),
    }
}

/// What the window shows, taken back from the program's side: the trees changed made into rows first.
fn take_live() -> Live {
    crate::os::tree::flush();
    let mut live = WORLD.with(|w| w.borrow_mut().live.take()).unwrap_or_default();
    // the toolbar's buttons down and greyed as their items are now
    if let Some(main) = main_window() {
        crate::os::menu::tool_states(main, &mut live);
    }
    live
}

/// Shows `dialog` over the window and waits for its answer, the window going on meanwhile: its button's
/// id and the dialog as it was answered. None when the window cannot be waited on (its program runs on
/// the window's own thread: a test's [`Os::new`], a picture), or it closed before an answer. While it
/// waits, nothing else of the program runs (its timers too wait).
pub(crate) fn wait_for_answer(dialog: phai_surface::Dialog) -> Option<(String, phai_surface::Dialog)> {
    wait_for_answer_in(dialog, None)
}

/// [`wait_for_answer`] for a window to find a file or folder in (its parts are [`phai_surface::folders`]'s):
/// the window looks through the folders itself as they are clicked, the program's code waiting.
pub(crate) fn wait_for_answer_in(dialog: phai_surface::Dialog, folders: Option<phai_surface::folders::Folders>) -> Option<(String, phai_surface::Dialog)> {
    let (to, from) = BACK.with(|b| b.borrow().as_ref().map(|b| (b.to.clone(), b.from.clone())))?;
    crate::os::form::with_live(|l| l.dialog = Some(dialog));
    let folders = folders.map(Box::new);
    if to.send(Resp::Wait(take_live(), folders.clone())).is_err() {
        return None;
    }
    loop {
        match from.recv() {
            Ok(Req::Answer(id, d, live)) => {
                WORLD.with(|w| w.borrow_mut().live = Some(live));
                return Some((id, *d));
            }
            // the window asks nothing else while it waits; were it to, it is told the program still waits
            Ok(Req::Ev(_, live)) => {
                if to.send(Resp::Wait(live, folders.clone())).is_err() {
                    return None;
                }
            }
            Err(_) => return None,
        }
    }
}

impl Os {
    /// The program of the window the form made last.
    pub fn new() -> Os {
        let (form, _) = build();
        let live = take_live();
        let busy = WORLD.with(|w| w.borrow().timers.iter().any(|t| t.running));
        let main = main_window();
        let bar = main.and_then(crate::os::menu::bar_if_changed).or_else(|| main.and_then(crate::os::menu::bar)).unwrap_or_default();
        Os { form, live, busy, quit: false, bar, link: None, folders: None }
    }

    /// Runs `f` as the program's own code runs (a test calling a control's methods, as a click's method
    /// would): with what the window shows lent to it, here on the window's thread. A window whose program
    /// runs on a thread of its own ([`run_with`]): `f` runs with nothing lent, and changes nothing shown.
    pub fn as_program<R>(&mut self, f: impl FnOnce() -> R) -> R {
        if self.link.is_some() {
            return f();
        }
        let live = std::mem::take(&mut self.live);
        WORLD.with(|w| w.borrow_mut().live = Some(live));
        let r = f();
        self.live = take_live();
        r
    }

    /// Whether the program's code waits on the open dialog's answer (nothing else of it runs now).
    pub fn waiting(&self) -> bool {
        self.link.as_ref().is_some_and(|l| l.waiting)
    }

    /// Runs `ev` on the program's side with what the window shows lent to it: here, or on the program's
    /// thread. While the program waits on a dialog, nothing is sent.
    fn send(&mut self, ev: Ev) -> Did {
        let live = std::mem::take(&mut self.live);
        let did = match self.link.as_mut() {
            None => {
                WORLD.with(|w| w.borrow_mut().live = Some(live));
                let did = serve(ev);
                self.live = take_live();
                did
            }
            Some(link) if link.waiting => {
                self.live = live;
                return Did::default();
            }
            Some(link) => {
                if link.to.send(Req::Ev(ev, live)).is_err() {
                    // the program's thread has ended (its code panicked): the window closes
                    self.quit = true;
                    return Did::default();
                }
                self.take_answer()
            }
        };
        self.busy = did.busy;
        self.quit |= did.quit;
        if let Some(bar) = &did.bar {
            self.bar = bar.clone();
        }
        did
    }
}

impl Os {
    /// What the program's thread answered: what it did, or that it now waits on a dialog.
    fn take_answer(&mut self) -> Did {
        let Some(link) = self.link.as_mut() else { return Did::default() };
        match link.from.recv() {
            Ok(Resp::Done(did, live)) => {
                link.waiting = false;
                self.live = live;
                did
            }
            Ok(Resp::Wait(live, folders)) => {
                link.waiting = true;
                self.live = live;
                self.folders = folders;
                Did { ran: true, ..Did::default() }
            }
            Err(_) => {
                self.quit = true;
                Did::default()
            }
        }
    }
}

impl Default for Os {
    fn default() -> Os {
        Os::new()
    }
}

impl crate::drawn::Program for Os {
    fn form(&self) -> &Form<'static> {
        self.form
    }
    fn live(&self) -> &Live {
        &self.live
    }
    fn live_mut(&mut self) -> &mut Live {
        &mut self.live
    }
    fn typed(&mut self, id: &str) {
        self.send(Ev::Typed(id.to_string()));
    }
    fn clicked(&mut self, c: &Control<'static>) {
        self.send(Ev::Clicked(c.id.to_string()));
    }
    fn chose(&mut self, id: &str, _index: usize) {
        self.send(Ev::Chose(id.to_string()));
    }
    fn selection(&mut self, id: &str) {
        self.chose(id, 0);
    }
    fn split_moved(&mut self, id: &str) {
        self.send(Ev::SplitMoved(id.to_string()));
    }
    fn list_part(&mut self, id: &str, hit: phai_surface::ListHit) {
        self.send(Ev::Part(id.to_string(), hit));
    }
    fn open_row(&mut self, id: &str, index: usize) {
        let col = self.live.lists.get(id).and_then(|l| l.col);
        self.send(Ev::Open(id.to_string(), index, col));
    }
    fn tab(&mut self, id: &str, hit: phai_surface::TabHit) {
        if let phai_surface::TabHit::Show(i) = hit {
            self.send(Ev::Tab(id.to_string(), i));
        }
    }
    fn tick(&mut self) -> bool {
        self.send(Ev::Tick).ran
    }
    fn busy(&self) -> bool {
        // a timer running wants the window to come back soon
        self.busy
    }
    fn title(&self) -> Option<String> {
        // the title the program set (`set_title`), when it set one
        self.live.text.get(crate::os::form::TITLE).cloned()
    }
    fn menu(&mut self, id: &str) {
        self.send(Ev::Menu(id.to_string()));
    }
    fn dialog_closed(&mut self, id: &str, d: phai_surface::Dialog) {
        // the answer the program's code waits on; a dialog it did not wait on (a message with OK on a
        // window that cannot wait) is closed and that is all
        self.folders = None;
        // a box the program opened without waiting on it (a grid's cell): its answer told as what happened
        if !self.waiting() {
            if id.starts_with(crate::os::grid::CELL) {
                let words = d.input.map(|e| e.text).unwrap_or_default();
                self.send(Ev::Answered(id.to_string(), words));
            }
            return;
        }
        let Some(link) = self.link.as_mut().filter(|l| l.waiting) else { return };
        let live = std::mem::take(&mut self.live);
        if link.to.send(Req::Answer(id.to_string(), Box::new(d), live)).is_err() {
            self.quit = true;
            return;
        }
        let did = self.take_answer();
        self.busy = did.busy;
        self.quit |= did.quit;
        if let Some(bar) = &did.bar {
            self.bar = bar.clone();
        }
    }
    fn dialog_changed(&mut self, id: &str) {
        // a window to find a file in: into a folder clicked, up, a place, a kind of file, a new folder
        if let (Some(f), Some(d)) = (self.folders.as_mut(), self.live.dialog.as_mut()) {
            f.changed(d, id);
        }
    }
    fn menu_named(&self, name: &str) -> Option<Vec<phai_surface::MenuItem>> {
        self.bar.iter().find(|(n, _, _)| n == name).map(|(_, _, rows)| rows.clone())
    }
    fn context(&mut self, on: Option<&str>, x: i32, y: i32) -> bool {
        self.send(Ev::Context(on.map(str::to_string), x, y)).opened
    }
    fn order(&mut self) -> Option<crate::drawn::Order> {
        std::mem::take(&mut self.quit).then_some(crate::drawn::Order::Close)
    }
}

/// Runs the first window until it closes. `PHAI_PICTURE=out.png` draws it to a picture instead
/// (and `PHAI_SCALE=2` at 200 %): to see a program's window where it cannot be opened.
pub(crate) fn run() {
    if let Ok(out) = std::env::var("PHAI_PICTURE") {
        use crate::drawn::Program;
        let mut os = Os::new();
        if let Some(s) = std::env::var("PHAI_SCALE").ok().and_then(|s| s.parse::<f32>().ok()) {
            crate::drawn::set_scale(s);
        }
        os.tick();
        let c = crate::drawn::picture_scaled(&mut os, None);
        if let Err(e) = crate::drawn::save_png(&c, std::path::Path::new(&out)) {
            eprintln!("{out}: {e}");
            std::process::exit(1);
        }
        return;
    }
    // the program's code on this thread, the window on its own: the code may wait for an answer
    let ended = run_with(|os| {
        let title = os.form.title.to_string();
        let app_id: String = os.form.name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        crate::drawn::run(&title, &app_id, os).map_err(|e| format!("{title}: {e}"))
    });
    if let Err(e) = ended {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os::form::Place;

    fn ctl(dock: &'static str, anchor: &'static str, b: [i32; 4]) -> Ctl {
        Ctl::new(1, "label", "x", "", "", Place { x: b[0], y: b[1], w: b[2], h: b[3], anchor, dock, within: (400, 300), phone: "read" })
    }

    #[test]
    fn docks_take_their_edges_and_fill_takes_the_rest() {
        let a = ctl("fill", "", [0, 0, 10, 10]);
        let b = ctl("bottom", "", [0, 0, 0, 26]);
        let c = ctl("top", "", [0, 0, 0, 30]);
        let d = ctl("none", "left top right", [16, 40, 100, 20]);
        let got = places(&[&a, &b, &c, &d], (400, 300));
        assert_eq!(got[1], ([0, 274, 400, 26], 13), "a status bar at the bottom");
        assert_eq!(got[2], ([0, 0, 400, 30], 7));
        assert_eq!(got[0], ([0, 30, 400, 244], 15), "fill between them, though made first");
        assert_eq!(got[3], ([16, 40, 100, 20], 7));
        assert_eq!(anchor_bits(""), 3);
        assert_eq!(anchor_bits("all"), 15);
        assert_eq!(anchor_bits("Left, Bottom"), 9);
        // a dock taller than what is left: nothing negative
        let big = ctl("top", "", [0, 0, 0, 500]);
        let after = ctl("fill", "", [0, 0, 0, 0]);
        let got = places(&[&big, &after], (400, 300));
        assert_eq!(got[1].0, [0, 500, 400, 0]);
    }
}
