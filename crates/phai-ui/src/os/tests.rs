//! What Phai DB Studio's windows needed on Linux (2026-12-17), each as the program's code calls it: the
//! text box's choice and paste, the number box, ticks of a checked list, a ListView, a web page control with
//! no engine, a window's title and answer, a menu item's words, a grid's copy and its rows' tags, work from
//! another thread, a colour.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::os::ctl::{CheckedListBox, Control, Grid, ListView, NumericUpDown, TextBox, WebBrowser};
use crate::os::form::{self, Place};
use crate::os::win::HWND;

fn place() -> Place {
    Place { x: 0, y: 0, w: 200, h: 120, anchor: "", dock: "none", within: (400, 300), phone: "read" }
}

fn window() -> (HWND, HWND) {
    form::window("Test", "ทดสอบ", (400, 300), true)
}

#[test]
fn a_text_box_chooses_and_pastes_by_utf16_places() {
    let (_, area) = window();
    let b = TextBox(form::control(area, "textarea", "sql", "", "", place()));
    b.set_text("SELECT ไทย 😀 FROM t");
    // "SELECT " is 7, ไทย 3, a space, the face 2 UTF-16 places
    b.select(7, 3);
    assert_eq!(b.selected_text(), "ไทย");
    assert_eq!((b.selection_start(), b.selection_length()), (7, 3));
    b.paste_text("x");
    assert_eq!(b.text(), "SELECT x 😀 FROM t");
    assert_eq!((b.selection_start(), b.selection_length()), (8, 0), "the caret after what was put in");
    // a place inside the face's two halves, or past the end: never inside a letter
    b.select(10, 1);
    assert!(b.selected_text() == "😀" || b.selected_text().is_empty(), "{}", b.selected_text());
    b.select(999, 5);
    assert_eq!((b.selected_text().as_str(), b.selection_start()), ("", b.text().encode_utf16().count()));
    // nothing chosen: put in at the caret
    b.select(0, 0);
    b.paste_text("-- ");
    assert!(b.text().starts_with("-- SELECT x"));
}

#[test]
fn a_number_box_keeps_within_its_range() {
    let (_, area) = window();
    let n = NumericUpDown(form::control(area, "number", "port", "", "3306", place()));
    form::set_range(n.hwnd(), 1, 65535);
    assert_eq!(n.value(), 3306);
    n.set_value(70000);
    assert_eq!((n.value(), n.text().as_str()), (65535, "65535"));
    n.down_button();
    assert_eq!(n.value(), 65534);
    n.set_text("abc");
    assert_eq!(n.value(), 1, "words that are no number: its least");
}

#[test]
fn a_checked_list_keeps_its_ticks() {
    let (_, area) = window();
    let c = CheckedListBox(form::control(area, "checkedlist", "rights", "", "", place()));
    form::set_items(c.hwnd(), &["SELECT", "INSERT", "UPDATE"]);
    c.set_checked(2, true);
    c.set_checked(0, true);
    c.set_checked(9, true);
    assert_eq!(c.checked_indices(), [0, 2], "a line not there is never ticked");
    c.set_checked(0, false);
    assert!(!c.checked(0) && c.checked(2));
}

#[test]
fn a_list_view_is_a_grid_that_cannot_be_changed() {
    let (_, area) = window();
    let v = ListView(form::control(area, "list", "slots", "", "", place()));
    form::set_columns(v.hwnd(), &[("Name", 120), ("Kind", 80)]);
    assert_eq!(v.items_add(&["owner", "password"]), 0);
    assert_eq!(v.items_add(&["recovery key", "key"]), 1);
    assert_eq!((v.items_count(), v.cell(1, 0).as_str()), (2, "recovery key"));
    assert_eq!(v.selected_index(), None);
    v.select(1);
    assert_eq!(v.selected_index(), Some(1));
    assert!(!crate::os::grid::editable(v.hwnd(), 0));
    assert!(crate::os::grid::cell_editor(v.hwnd(), 0, 0).is_none(), "a ListView's cell opens no box");
    v.items_clear();
    assert_eq!(v.items_count(), 0);
}

#[test]
fn a_web_page_says_it_cannot_be_shown() {
    let (_, area) = window();
    let p = WebBrowser(form::control(area, "browser", "page", "", "", place()));
    assert!(p.text().contains("Linux"), "{}", p.text());
    p.navigate("file:///lessons/index.html");
    assert_eq!(p.url(), "file:///lessons/index.html");
    assert!(!p.ready() && p.message().is_empty());
}

#[test]
fn a_window_s_title_and_answer() {
    let (win, _) = window();
    assert_eq!(form::title(win), "ทดสอบ");
    form::set_title(win, "สตูดิโอฐานข้อมูลไผ่ · Phai DB Studio 1.1");
    assert_eq!(form::title(win), "สตูดิโอฐานข้อมูลไผ่ · Phai DB Studio 1.1");
    form::close_with(win, form::DialogResult::Ok);
    assert_eq!(form::take_result(win), form::DialogResult::Ok);
    assert_eq!(form::take_result(win), form::DialogResult::Cancel, "taken once; closed otherwise is Cancel");
    // work handed to a window that has closed is refused
    assert!(!crate::os::invoke::Invoker::new(win).post(Box::new(|_, _| {})));
}

#[test]
fn a_menu_item_s_words_change() {
    let (win, _) = window();
    let items = vec![crate::os::menu::Item { id: "select_rows", label: "Select Top 1000 Rows", ..Default::default() }];
    crate::os::menu::menu_bar(win, vec![crate::os::menu::Menu { label: "Table", items }], |_| {});
    for n in [200, 500, 200, 500] {
        crate::os::menu::set_item_text(win, "select_rows", &format!("Select Top {n} Rows"));
    }
    let bar = crate::os::menu::bar(win).expect("a bar");
    assert_eq!(bar[0].2[0].words, "Select Top 500 Rows");
}

#[test]
fn a_grid_copies_with_or_without_headings_and_tags_its_rows() {
    let (_, area) = window();
    let g = Grid(form::control(area, "grid", "fields", "", "", place()));
    form::set_columns(g.hwnd(), &[("Name", 100), ("Type", 80)]);
    g.fill(&[vec!["id".into(), "INTEGER".into()], vec!["name".into(), "TEXT".into()]]);
    g.rows_add(&["note", "TEXT"]);
    g.rows_swap(0, 1);
    let tags: Vec<usize> = crate::os::grid::grid_tagged_rows(g.hwnd()).into_iter().map(|(t, _)| t).collect();
    assert_eq!(tags, [2, 1, 0], "each row's first place wherever it moved, 0 for one added since");
    g.select_row(0);
    assert!(g.copy_rows().starts_with("Name\tType"));
    crate::os::props::copy_headers(g.hwnd(), false);
    assert_eq!(g.copy_rows(), "name\tTEXT");
    assert!(crate::os::grid::truthy("✓") && !crate::os::grid::truthy("0"));
}

#[test]
fn work_from_another_thread_runs_on_the_program_s_at_the_next_tick() {
    struct Program {
        got: Vec<usize>,
    }
    let (win, _) = window();
    let program = std::rc::Rc::new(std::cell::RefCell::new(Program { got: Vec::new() }));
    let busy = std::rc::Rc::new(std::cell::Cell::new(false));
    {
        let (program, busy) = (program.clone(), busy.clone());
        crate::os::invoke::serve(win, move |work| {
            if busy.get() {
                return Some(work);
            }
            work(&mut *program.borrow_mut(), &());
            None
        });
    }
    let inv = crate::os::invoke::Invoker::new(win);
    let ran = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..4)
        .map(|t| {
            let ran = ran.clone();
            std::thread::spawn(move || {
                for i in 0..100 {
                    let ran = ran.clone();
                    assert!(inv.post(Box::new(move |p, _| {
                        if let Some(p) = p.downcast_mut::<Program>() {
                            p.got.push(t * 1000 + i);
                        }
                        ran.fetch_add(1, Ordering::SeqCst);
                    })));
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(ran.load(Ordering::SeqCst), 0, "nothing runs on the threads that posted it");
    // while one of the program's methods has it, the work waits
    busy.set(true);
    assert!(!crate::os::invoke::run_waiting());
    busy.set(false);
    // 400 posted: 256 a tick, the rest at the next
    assert!(crate::os::invoke::run_waiting());
    assert_eq!(ran.load(Ordering::SeqCst), crate::os::invoke::MOST_A_TICK);
    assert!(crate::os::invoke::run_waiting());
    assert_eq!(ran.load(Ordering::SeqCst), 400);
    // each thread's work in the order it was posted
    let got = program.borrow().got.clone();
    assert_eq!(got.len(), 400);
    for t in 0..4 {
        let mine: Vec<usize> = got.iter().copied().filter(|x| x / 1000 == t).collect();
        assert_eq!(mine, (0..100).map(|i| t * 1000 + i).collect::<Vec<_>>());
    }
    // `send` on the program's own thread runs at once (it would wait on itself)
    let before = ran.load(Ordering::SeqCst);
    let r = ran.clone();
    inv.send(Box::new(move |_, _| {
        r.fetch_add(1, Ordering::SeqCst);
    }));
    assert_eq!(ran.load(Ordering::SeqCst), before + 1);
    crate::os::invoke::gone(win);
    assert!(!inv.post(Box::new(|_, _| {})), "a window gone takes no more");
}

#[test]
fn a_toolbar_hidden_hides_its_buttons_not_the_window() {
    let (win, area) = window();
    let tools = vec![crate::os::menu::Tool { id: "refresh", label: "Refresh", glyph: 0, toggle: false }];
    let bar = crate::os::menu::toolbar(win, area, tools, 34, |_| {});
    assert_ne!(bar, win, "the toolbar's own handle");
    let id = format!("{}refresh", crate::os::menu::TOOL);
    let states = || {
        let mut live = form::with_live(|l| l.clone());
        crate::os::menu::tool_states(win, &mut live);
        live
    };
    assert!(!states().hidden.contains(&id));
    crate::os::win::show(bar, false);
    let live = states();
    assert!(live.hidden.contains(&id), "its buttons hidden");
    assert!(!form::with_ctl(win, |c| c.code_hidden).unwrap_or(false), "the window stays");
    crate::os::win::show(bar, true);
    assert!(!states().hidden.contains(&id), "shown again");
}

#[test]
fn a_split_under_the_toolbar_takes_its_panes_controls_with_it() {
    use crate::drawn::Program;
    let (win, area) = window();
    let p = |x, y, w, h, dock| Place { x, y, w, h, anchor: "", dock, within: (400, 300), phone: "read" };
    let split = form::control(area, "split", "panes", "", "", p(0, 0, 400, 274, "fill"));
    let head = form::control(area, "label", "head", "", "Explorer", p(10, 7, 100, 20, "none"));
    let right = form::control(area, "label", "right", "", "Details", p(210, 7, 100, 20, "none"));
    form::set_split(split, true, 200, &["head"], &["right"]);
    let _ = (head, right);
    form::control(area, "statusbar", "status", "", "Ready", p(0, 0, 0, 26, "bottom"));
    crate::os::menu::toolbar(win, area, vec![crate::os::menu::Tool { id: "refresh", label: "Refresh", glyph: 0, toggle: false }], 34, |_| {});
    let mut os = crate::os::Os::new();
    os.tick();
    let form = *os.form();
    let r = |id: &str| form.get(id).unwrap().bounds;
    assert_eq!(r("panes")[1], 34, "the split under the toolbar");
    assert_eq!(r("panes")[3], 300 - 34 - 26, "and over the status bar");
    assert_eq!((r("head")[0], r("head")[1]), (10, 41), "its first pane's words went down with it");
    assert_eq!((r("right")[0], r("right")[1]), (210, 41), "and its second's");
}
