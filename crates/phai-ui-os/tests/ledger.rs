//! A Windows form on Linux with what step ล2 of docs/linux-plan.md brings (pages, menus, dialogs that
//! wait, files, a grid, a tree, a split container): the form `ledger/main_window.phf`, the code Studio
//! writes for Linux from it (`ledger/os/main_window_ui.rs`, kept in step by phai-form's test) and the
//! program's own code (`ledger/main_window.rs`, the same on Windows), used through phai-app's `Program`.
//!
//! A second window (`ledger/entry_dialog.phf`) opens over it with `show_dialog_for`, each window on a thread of
//! its own.
//!
//! `PHAI_PICTURE=out.png cargo test -p phai-ui-os --test ledger`: the window drawn, at each step.

extern crate phai_ui_os as phai_ui;

#[path = "ledger/entry_dialog.rs"]
mod entry_dialog;
#[path = "ledger/os/entry_dialog_ui.rs"]
mod entry_dialog_ui;
#[path = "ledger/main_window.rs"]
mod main_window;
#[path = "ledger/os/main_window_ui.rs"]
mod main_window_ui;

use phai_ui::drawn::Program;

fn picture(os: &mut phai_ui_os::Os, step: &str) {
    if let Ok(out) = std::env::var("PHAI_PICTURE") {
        let c = phai_ui::drawn::picture(os, None);
        let path = out.replace(".png", &format!("-{step}.png"));
        phai_ui::drawn::save_png(&c, std::path::Path::new(&path)).expect("the picture");
    }
}

fn click(os: &mut phai_ui_os::Os, id: &str) {
    assert!(!os.waiting(), "nothing is clicked while a dialog waits");
    let c = *os.form().get(id).unwrap_or_else(|| panic!("{id} is on the form"));
    os.clicked(&c);
}

/// The middle of control `id` where the window `size` lays it out.
fn middle(os: &phai_ui_os::Os, id: &str) -> (i32, i32) {
    let f = os.form();
    let area = phai_surface::Rect::new(0, 0, f.size[0], f.size[1]);
    let at = f.controls.iter().position(|c| c.id == id).expect("on the form");
    let r = f.layout_live(area, os.live())[at];
    (r.x + r.w / 2, r.y + r.h / 2)
}

#[test]
fn pages_of_a_tab_control() {
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let form = *os.form();
    let tabs = form.get("pages").expect("the tab control");
    assert_eq!(tabs.kind, phai_surface::Kind::Tabs);
    assert!(tabs.is("pages"), "Windows' TabControl: phai-surface's tabs of class pages");
    let live = os.live();
    assert_eq!(live.tabs["pages"].names, ["บัญชี", "ตั้งค่า"]);
    assert_eq!(live.tabs["pages"].shown, 0);
    assert!(!live.hidden.contains("balance") && !live.hidden.contains("deposit"), "page 1's controls show");
    assert!(live.hidden.contains("dark"), "page 2's do not");
    picture(&mut os, "1-pages");

    // a click on the second tab, where phai-app finds it: its page shows, the method runs
    let r = phai_surface::Rect::new(tabs.bounds[0], tabs.bounds[1], tabs.bounds[2], tabs.bounds[3]);
    let second = phai_surface::tabs::page_places(r, &os.live().tabs["pages"])[1].expect("in the row");
    phai_ui::drawn::click(&mut os, second.x + second.w / 2, second.y + second.h / 2);
    assert_eq!(os.live().tabs["pages"].shown, 1);
    assert!(os.live().hidden.contains("balance") && os.live().hidden.contains("deposit"));
    assert!(!os.live().hidden.contains("dark"));
    assert_eq!(os.live().text["status"], "หน้า 2");
    picture(&mut os, "2-second-page");

    // a click on the page itself is no tab's
    let (x, y) = (r.x + r.w - 20, r.y + r.h - 20);
    phai_ui::drawn::click(&mut os, x, y);
    assert_eq!(os.live().tabs["pages"].shown, 1);

    // the program's code: back to the first by a click on its tab, then select_tab from a button
    let first = phai_surface::tabs::page_places(r, &os.live().tabs["pages"])[0].expect("in the row");
    phai_ui::drawn::click(&mut os, first.x + 5, first.y + 5);
    assert_eq!((os.live().tabs["pages"].shown, os.live().text["status"].as_str()), (0, "หน้า 1"));
    let (x, y) = middle(&os, "deposit");
    phai_ui::drawn::click(&mut os, x, y);
    assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 100 บาท", "a button on the page shown is clicked");
    click(&mut os, "settings");
    assert_eq!(os.live().tabs["pages"].shown, 1, "select_tab");
    assert_eq!(os.live().text["status"], "หน้า 2", "its method ran, as on Windows");
    assert!(os.live().hidden.contains("deposit"));
}

/// The middle of row `id` of the menu open now.
fn menu_row(os: &phai_ui_os::Os, id: &str) -> (i32, i32) {
    let f = os.form();
    let area = phai_surface::Rect::new(0, 0, f.size[0], f.size[1]);
    let m = os.live().menu.as_ref().expect("a menu open");
    let (_, rows) = m.places(area);
    let at = m.items.iter().position(|i| i.id == id).unwrap_or_else(|| panic!("{id} in the menu"));
    let r = rows[at];
    (r.x + r.w / 2, r.y + r.h / 2)
}

#[test]
fn the_menu_bar_and_a_context_menu() {
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let form = *os.form();
    // the bar across the top, the form's controls under it, the window taller by it
    let bar = form.controls[0];
    assert!(bar.is("menubar") && bar.bounds == [0, 0, 640, phai_ui::menu::BAR_H]);
    assert_eq!(bar.text, "m0 | แฟ้ม\nm1 | มุมมอง", "Windows' & taken out");
    assert_eq!(form.size, [640, 594 + phai_ui::menu::BAR_H]);
    assert_eq!(form.get("pages").map(|c| c.bounds[1]), Some(42 + phai_ui::menu::BAR_H));
    let file = os.menu_named("m0").expect("the first menu");
    let ids: Vec<&str> = file.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["add_entry", "import_clicked", "export_clicked", "folder_clicked", "", "exit_clicked"], "a line between");
    assert_eq!(file[2].keys, "Ctrl+E");
    let view = os.menu_named("m1").expect("the second");
    assert!(view[0].checked);
    assert_eq!(view[1].words, "ภาษา");
    assert_eq!(view[1].sub.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["thai_clicked", "english_clicked"]);
    assert!(os.menu_named("m9").is_none());

    // a click on มุมมอง opens it; แถบสถานะ chosen: its tick turned, its method hides the status bar
    let area = phai_surface::Rect::new(0, 0, form.size[0], form.size[1]);
    let view_title = (0..area.w).step_by(4).find_map(|x| form.bar_hit(area, os.live(), x, 15).filter(|h| h.2 == "m1").map(|h| h.3)).expect("its title");
    phai_ui::drawn::click(&mut os, view_title.x + view_title.w / 2, view_title.y + view_title.h / 2);
    assert_eq!(os.live().menu.as_ref().map(|m| m.from.as_str()), Some("m1"));
    picture(&mut os, "3-menu");
    let (x, y) = menu_row(&os, "status_toggled");
    phai_ui::drawn::click(&mut os, x, y);
    assert!(os.live().menu.is_none(), "closed once chosen");
    assert!(os.live().hidden.contains("status"), "its method ran");
    assert!(!os.menu_named("m1").unwrap()[0].checked, "check_on_click: the tick turned, the window told");

    // its shortcut, from anywhere in the window (its save window cannot wait here: as cancelled)
    os.status_toggled_back();
    phai_ui::drawn::key(&mut os, phai_ui::drawn::Key::Ctrl('e', false), None);
    assert_eq!(os.live().text["status"], "ไม่ได้ส่งออก");

    // the right button on ฝาก 100: its context menu where it was pressed, after its Opening (ถอนคืน
    // greyed with nothing put in), the hidden row left out
    let (x, y) = middle(&os, "deposit");
    phai_ui::drawn::click_with(&mut os, x, y, 0x111);
    let m = os.live().menu.clone().expect("the context menu");
    assert_eq!(m.items.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["deposit_500", "", "undo_deposit"]);
    assert!(m.items[2].off);
    assert!(m.top >= y - 1 && m.top <= y + 1, "at the pointer");
    picture(&mut os, "4-context-menu");
    let (rx, ry) = menu_row(&os, "deposit_500");
    phai_ui::drawn::click(&mut os, rx, ry);
    assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 500 บาท");
    phai_ui::drawn::click_with(&mut os, x, y, 0x111);
    assert!(!os.live().menu.as_ref().unwrap().items[2].off, "usable now");
    let (rx, ry) = menu_row(&os, "undo_deposit");
    phai_ui::drawn::click(&mut os, rx, ry);
    // its question cannot wait on a window run on the program's own thread: shown, answered None
    assert_eq!(os.live().dialog.as_ref().map(|d| d.message.as_str()), Some("ถอนคืนทั้ง 500 บาท?"));
    assert!(!os.waiting());
    assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 500 บาท");
    os.live_mut().dialog = None;
    // the right button where there is no context menu: none
    phai_ui::drawn::click_with(&mut os, area.w - 30, area.h - 60, 0x111);
    assert!(os.live().menu.is_none());

    // ออก closes the window
    os.menu("exit_clicked");
    assert_eq!(os.order(), Some(phai_ui::drawn::Order::Close));
}

trait Back {
    fn status_toggled_back(&mut self);
}

impl Back for phai_ui_os::Os {
    /// The status bar shown again through its menu row, as a person would.
    fn status_toggled_back(&mut self) {
        self.menu("status_toggled");
        assert!(!self.live().hidden.contains("status"));
    }
}

/// Typed as a person types: each letter, then a key.
fn type_keys(os: &mut phai_ui_os::Os, words: &str) {
    for c in words.chars() {
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Char(c), None);
    }
}

#[test]
fn dialogs_wait_for_their_answer() {
    use phai_ui::drawn::Key;
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let ended = phai_ui_os::run_with(|os| {
        // 500 put in through the context menu
        let (x, y) = middle(os, "deposit");
        phai_ui::drawn::click_with(os, x, y, 0x111);
        let (rx, ry) = menu_row(os, "deposit_500");
        phai_ui::drawn::click(os, rx, ry);
        assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 500 บาท", "the program's code ran on its own thread");

        // ถอนคืน asks first: the program's method waits on the question, the window goes on
        phai_ui::drawn::click_with(os, x, y, 0x111);
        let (rx, ry) = menu_row(os, "undo_deposit");
        phai_ui::drawn::click(os, rx, ry);
        assert!(os.waiting());
        let d = os.live().dialog.clone().expect("the question");
        assert_eq!(d.message, "ถอนคืนทั้ง 500 บาท?");
        assert_eq!(d.title, "สมุดบัญชี", "the window's title");
        assert_eq!(d.buttons.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["No", "Yes"]);
        assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 500 บาท", "nothing done before the answer");
        picture(os, "5-question");
        // the window is drawn and clicked meanwhile; a click on the form goes nowhere (the dialog is modal),
        // the program's timers and methods wait
        phai_ui::drawn::click(os, x, y);
        assert!(!os.tick(), "nothing runs while it waits");
        assert!(os.waiting() && os.live().dialog.is_some());
        // Escape: No
        phai_ui::drawn::key(os, Key::Escape, None);
        assert!(!os.waiting() && os.live().dialog.is_none());
        assert_eq!(os.live().text["status"], "ไม่ได้ถอน");
        assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 500 บาท");
        // again, Enter: Yes
        phai_ui::drawn::click_with(os, x, y, 0x111);
        let (rx, ry) = menu_row(os, "undo_deposit");
        phai_ui::drawn::click(os, rx, ry);
        phai_ui::drawn::key(os, Key::Enter, None);
        assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 0 บาท");
        assert_eq!(os.live().text["status"], "ถอนแล้ว", "the rest of the method ran after the answer");

        // input_box: what it holds chosen, typing replaces it
        click(os, "settings");
        click(os, "rename");
        assert!(os.waiting());
        let line = os.live().dialog.as_ref().and_then(|d| d.input.clone()).expect("a line to type in");
        assert_eq!((line.text.as_str(), line.anchor, line.caret), ("บัญชีหลัก", Some(0), "บัญชีหลัก".len()));
        type_keys(os, "ออมทรัพย์");
        picture(os, "6-input");
        phai_ui::drawn::key(os, Key::Enter, None);
        assert_eq!(os.live().text["account"], "ออมทรัพย์");
        click(os, "rename");
        phai_ui::drawn::key(os, Key::Escape, None);
        assert_eq!((os.live().text["account"].as_str(), os.live().text["status"].as_str()), ("ออมทรัพย์", "ไม่ได้เปลี่ยนชื่อ"));
        click(os, "rename");
        phai_ui::drawn::key(os, Key::Backspace, None);
        phai_ui::drawn::key(os, Key::Enter, None);
        assert_eq!(os.live().text["status"], "ชื่อว่างไม่ได้", "an empty answer is an answer, not a cancel");

        // the window closes while a question waits: the program's code hears no answer and goes on
        click(os, "rename");
        assert!(os.waiting());
        "closed"
    });
    assert_eq!(ended, "closed", "the program's side ended with its window, nothing left waiting");
}

/// A real window (Windows' own, or Phai Desktop's), run as `form::run` runs it: the window on its own
/// thread, the program's code on this one; a question asked from a menu row waits while the window is
/// drawn, then answered and closed. `cargo test -p phai-ui-os --test ledger -- --ignored` on a desktop.
#[test]
#[ignore]
fn a_real_window_on_its_own_thread() {
    use phai_ui::drawn::Order;
    struct Driven<'a> {
        os: &'a mut phai_ui_os::Os,
        ticks: u32,
    }
    impl Program for Driven<'_> {
        fn form(&self) -> &phai_surface::Form<'static> {
            self.os.form()
        }
        fn live(&self) -> &phai_surface::Live {
            self.os.live()
        }
        fn live_mut(&mut self) -> &mut phai_surface::Live {
            self.os.live_mut()
        }
        fn clicked(&mut self, c: &phai_surface::Control<'static>) {
            self.os.clicked(c)
        }
        fn dialog_closed(&mut self, id: &str, d: phai_surface::Dialog) {
            self.os.dialog_closed(id, d)
        }
        fn tick(&mut self) -> bool {
            self.ticks += 1;
            match self.ticks {
                19 => assert!(self.os.context(Some("deposit"), 60, 140), "its context menu"),
                20 => {
                    self.os.live_mut().menu = None;
                    self.os.menu("deposit_500")
                }
                29 => assert!(self.os.context(Some("deposit"), 60, 140), "its context menu"),
                30 => {
                    self.os.live_mut().menu = None;
                    self.os.menu("undo_deposit")
                }
                // the question waits while the window is drawn some 30 times, then is answered
                40 => assert!(self.os.waiting() && self.os.live().dialog.is_some()),
                60 => {
                    let d = self.os.live_mut().dialog.take().expect("still asked");
                    self.os.dialog_closed("Yes", d);
                }
                61 => assert_eq!(self.os.live().text["balance"], "ยอดคงเหลือ 0 บาท"),
                _ => {}
            }
            self.os.tick()
        }
        fn order(&mut self) -> Option<Order> {
            (self.ticks > 90).then_some(Order::Close).or_else(|| self.os.order())
        }
    }
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let started = std::time::Instant::now();
    let ended = phai_ui_os::run_with(|os| {
        phai_ui::drawn::run("สมุดบัญชี", "ledger", &mut Driven { os, ticks: 0 }).map_err(|e| e.to_string())
    });
    assert_eq!(ended, Ok(()));
    eprintln!("opened, used and closed in {:?}", started.elapsed());
}

/// Part `id` of the open dialog given words `words`, then told to the window as a change, as typing does.
fn set_part(os: &mut phai_ui_os::Os, id: &str, words: &str) {
    if let Some(phai_surface::DialogPartKind::Text(e)) = os.live_mut().dialog.as_mut().and_then(|d| d.part_mut(id)).map(|p| &mut p.kind) {
        *e = phai_surface::Edit::new(words);
    }
    os.dialog_changed(id);
}

/// The open dialog answered with its button `id`, as a click on it.
fn answer(os: &mut phai_ui_os::Os, id: &str) {
    let d = os.live_mut().dialog.take().expect("a dialog open");
    os.dialog_closed(id, d);
}

/// The lines of the open dialog's list of folders and files.
fn listed(os: &phai_ui_os::Os) -> Vec<String> {
    match os.live().dialog.as_ref().and_then(|d| d.part(phai_surface::folders::LIST)).map(|p| &p.kind) {
        Some(phai_surface::DialogPartKind::List(l)) => l.combo.items.clone(),
        _ => panic!("a window of files open"),
    }
}

#[test]
fn files_saved_and_opened_in_phai_s_window() {
    use phai_surface::folders::{LIST, NAME, PATH};
    let dir = std::env::temp_dir().join(format!("phai-ledger-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("เก่า")).unwrap();
    std::fs::write(dir.join("โน้ต.txt"), "x").unwrap();
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let d2 = dir.clone();
    phai_ui_os::run_with(move |os| {
        let dir = d2;
        click(os, "deposit");
        // ส่งออก: the save window, its name offered; to the folder typed
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Ctrl('e', false), None);
        assert!(os.waiting());
        assert_eq!(os.live().dialog.as_ref().and_then(|d| d.text_of(NAME)).as_deref(), Some("บัญชี.csv"));
        set_part(os, PATH, &dir.display().to_string());
        assert_eq!(listed(os), ["เก่า/"], "the folder's folders; no .txt among the CSV files");
        picture(os, "7-save");
        answer(os, "ok");
        assert!(!os.waiting());
        assert_eq!(std::fs::read_to_string(dir.join("บัญชี.csv")).unwrap(), "ยอดคงเหลือ,100\n");
        assert_eq!(os.live().text["status"], "ส่งออก บัญชี.csv");

        // again: the file is there, asked before it is written over; No asks for the file again
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Ctrl('e', false), None);
        assert_eq!(listed(os), ["เก่า/", "บัญชี.csv"], "it starts where the last file went");
        set_part(os, NAME, "บัญชี");
        answer(os, "ok");
        assert_eq!(os.live().dialog.as_ref().map(|d| d.message.as_str()), Some("มีไฟล์ «บัญชี.csv» อยู่แล้ว เขียนทับไหม?"), "the kind's extension given");
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Escape, None);
        assert!(os.waiting() && os.live().dialog.as_ref().is_some_and(|d| d.text_of(NAME).as_deref() == Some("บัญชี")), "asked again, its name kept");
        answer(os, "cancel");
        assert_eq!(os.live().text["status"], "ไม่ได้ส่งออก");

        // เปิด: a click on the file names it; into a folder by its name
        click(os, "deposit");
        assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 200 บาท");
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Ctrl('o', false), None);
        assert_eq!(listed(os), ["เก่า/", "บัญชี.csv"]);
        if let Some(phai_surface::DialogPartKind::List(l)) = os.live_mut().dialog.as_mut().and_then(|d| d.part_mut(LIST)).map(|p| &mut p.kind) {
            l.combo.chosen = Some(1);
        }
        os.dialog_changed(LIST);
        assert_eq!(os.live().dialog.as_ref().and_then(|d| d.text_of(NAME)).as_deref(), Some("บัญชี.csv"));
        picture(os, "8-open");
        answer(os, "ok");
        assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 100 บาท", "read back");
        // a file that is not there: said, then asked again
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Ctrl('o', false), None);
        set_part(os, NAME, "ไม่มี.csv");
        answer(os, "ok");
        assert_eq!(os.live().dialog.as_ref().map(|d| d.message.as_str()), Some("ไม่พบไฟล์ «ไม่มี.csv»"));
        phai_ui::drawn::key(os, phai_ui::drawn::Key::Enter, None);
        assert!(listed(os).contains(&"บัญชี.csv".to_string()), "the window of files again");
        // a folder's name: gone into
        set_part(os, NAME, "เก่า");
        answer(os, "ok");
        assert!(listed(os).is_empty(), "inside เก่า");
        answer(os, "cancel");
        assert!(!os.waiting());

        // เลือกโฟลเดอร์
        os.menu("folder_clicked");
        set_part(os, PATH, &dir.join("เก่า").display().to_string());
        answer(os, "ok");
        assert_eq!(os.live().text["status"], dir.join("เก่า").display().to_string());
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Where list `id` is laid out in the window as designed.
fn rect_of(os: &phai_ui_os::Os, id: &str) -> phai_surface::Rect {
    let f = os.form();
    let area = phai_surface::Rect::new(0, 0, f.size[0], f.size[1]);
    let at = f.controls.iter().position(|c| c.id == id).expect("on the form");
    f.layout_live(area, os.live())[at]
}

/// The middle of column `k`'s heading in grid `id`, and of its cell in row `row` (as shown).
fn grid_spot(os: &phai_ui_os::Os, id: &str, k: usize, row: Option<usize>) -> (i32, i32) {
    let r = rect_of(os, id);
    let l = &os.live().lists[id];
    let c = phai_surface::list::column_rects(r, l)[k];
    match row {
        None => (c.x + c.w / 2, c.y + c.h / 2),
        Some(i) => {
            let cell = phai_surface::list::geo(r, l).cell(l.top, i);
            (c.x + c.w / 2, cell.y + cell.h / 2)
        }
    }
}

fn first_words(os: &phai_ui_os::Os, id: &str) -> Vec<String> {
    os.live().lists[id].rows.iter().map(|r| r.words.clone()).collect()
}

#[test]
fn a_grid_of_entries() {
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let g = *os.form().get("entries").expect("the grid");
    assert_eq!(g.kind, phai_surface::Kind::List, "DataGridView: phai-surface's list in its details view");
    os.tick();
    let l = &os.live().lists["entries"];
    assert_eq!(l.view, phai_surface::View::Details);
    assert_eq!(l.columns.iter().map(|c| c.words.as_str()).collect::<Vec<_>>(), ["รายการ", "วันที่", "จำนวน"]);
    assert!(l.columns[2].right, "a column aligned right");
    assert_eq!(first_words(&os, "entries"), ["ยกมา", "ค่าไฟ", "เงินเดือน"], "filled in loaded");
    assert_eq!(l.rows[1].cells, ["2026-12-05", "-820.50"], "the cells as their columns' format shows them");
    picture(&mut os, "grid-1");

    // a heading clicked: sorted by it up (numbers as numbers), again: down, its arrow in the header
    let (x, y) = grid_spot(&os, "entries", 2, None);
    phai_ui::drawn::click(&mut os, x, y);
    assert_eq!(first_words(&os, "entries"), ["ค่าไฟ", "ยกมา", "เงินเดือน"]);
    assert_eq!(os.live().lists["entries"].sort, Some((2, false)));
    phai_ui::drawn::click(&mut os, x, y);
    assert_eq!(first_words(&os, "entries"), ["เงินเดือน", "ยกมา", "ค่าไฟ"]);
    assert_eq!(os.live().lists["entries"].sort, Some((2, true)), "from the largest");

    // a row chosen: SelectionChanged, the program reads its cell
    let (x, y) = grid_spot(&os, "entries", 0, Some(1));
    phai_ui::drawn::click(&mut os, x, y);
    assert_eq!(os.live().text["status"], "ยกมา");
    // a double-click on its first cell: a box with its words; OK keeps what is typed, the grid's method runs
    phai_ui::drawn::click(&mut os, x, y);
    let d = os.live().dialog.as_ref().expect("the cell's box");
    assert_eq!(d.title, "รายการ");
    assert_eq!(d.input.as_ref().map(|e| e.text.as_str()), Some("ยกมา"));
    let ok = d.buttons[1].0.clone();
    let mut d = os.live_mut().dialog.take().unwrap();
    d.input = Some(phai_surface::Edit::new("ยอดยกมา"));
    os.dialog_closed(&ok, d);
    assert_eq!(os.live().lists["entries"].rows[1].words, "ยอดยกมา");
    assert_eq!(os.live().text["status"], "รวม 25679.5", "on_change ran");
    // Escape leaves it as it was
    phai_ui::drawn::click(&mut os, x + 1, y);
    phai_ui::drawn::click(&mut os, x + 1, y);
    answer(&mut os, "cancel");
    assert_eq!(os.live().lists["entries"].rows[1].words, "ยอดยกมา");
    // a read-only column: no box
    let (x2, y2) = grid_spot(&os, "entries", 1, Some(0));
    phai_ui::drawn::click(&mut os, x2, y2);
    phai_ui::drawn::click(&mut os, x2, y2);
    assert!(os.live().dialog.is_none(), "วันที่ is read only");

    // the program's own code: a row added (sorted grids keep it at the end until sorted again)
    click(&mut os, "deposit");
    assert_eq!(os.live().lists["entries"].rows.len(), 4);
    assert_eq!(os.live().lists["entries"].rows[3].cells, ["2026-12-16", "100.00"]);
    picture(&mut os, "grid-2-sorted");
}

/// The same grid's methods, called as a program calls them, over many rows.
#[test]
fn a_grid_s_methods_over_many_rows() {
    use phai_ui::ctl::Grid;
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    // the grid's handle, as the form made it (the one control 440 x 168)
    let h = (1..200).map(phai_ui::win::HWND).find(|h| phai_ui::ctl::Control::client_size(Grid(*h)) == (440, 168)).expect("the grid's handle");
    let g = Grid(h);
    // a hundred thousand rows: filled at once, only those in view drawn
    let t = std::time::Instant::now();
    let _ = phai_ui::drawn::picture(&mut os, None);
    let few = t.elapsed();
    let rows: Vec<Vec<String>> = (0..100_000).map(|i| vec![format!("แถว {i}"), "2026-12-16".into(), (i % 997).to_string()]).collect();
    let t = std::time::Instant::now();
    os.as_program(|| g.fill(&rows));
    os.live_mut().lists.get_mut("entries").unwrap().top = 0;
    let filled = t.elapsed();
    assert_eq!((g.rows_count(), os.live().lists["entries"].rows.len()), (100_000, 100_000));
    let t = std::time::Instant::now();
    let _ = phai_ui::drawn::picture(&mut os, None);
    let drawn = t.elapsed();
    eprintln!("100,000 rows: filled in {filled:?}, drawn in {drawn:?} (3 rows: {few:?})");
    assert!(drawn < few * 2 + std::time::Duration::from_millis(500), "only the rows in view are drawn: {drawn:?}, 3 rows {few:?}");
    os.as_program(|| g.select_row(99_999));
    assert_eq!(os.as_program(|| g.selected_row()), Some(99_999));
    assert!(os.live().lists["entries"].top > 99_000, "scrolled to it");
    // find, filters, sort and their way back
    os.as_program(|| g.find("แถว 4999"));
    assert_eq!(g.rows_count(), 11, "แถว 4999 and แถว 49990..49999");
    os.as_program(|| g.find(""));
    assert_eq!(g.rows_count(), 100_000);
    assert_eq!(g.cell(5, 0), "แถว 5", "back in their first order");
    os.as_program(|| g.set_column_filter(2, Some(&["0"])));
    assert_eq!(g.rows_count(), 101);
    assert_eq!(g.column_filter(2), Some(vec!["0".to_string()]));
    os.as_program(|| g.clear_filters());
    os.as_program(|| g.sort_by(0, false));
    assert_eq!(g.cell(0, 0), "แถว 99999", "words sorted as words");
    // a small table: set_cell, swap, remove, copy, CSV
    os.as_program(|| g.set_columns(&[("ชื่อ", 120), ("คะแนน", 80)]));
    assert_eq!((g.rows_count(), os.as_program(|| g.selected_row())), (0, None));
    os.as_program(|| g.rows_add(&["สมชาย", "90"]));
    os.as_program(|| g.rows_add(&["สมหญิง"]));
    os.as_program(|| g.set_cell(1, 1, "95"));
    os.as_program(|| g.set_cell(9, 1, "x"));
    assert_eq!(g.rows(), [vec!["สมชาย", "90"], vec!["สมหญิง", "95"]]);
    os.as_program(|| g.rows_swap(0, 1));
    assert_eq!(g.cell(0, 0), "สมหญิง");
    os.as_program(|| g.select_row(1));
    assert_eq!(os.as_program(|| g.copy_rows()), "ชื่อ\tคะแนน\r\nสมชาย\t90");
    let mut c = g.column(1);
    c.visible = false;
    os.as_program(|| g.set_column(1, c));
    assert_eq!(os.live().lists["entries"].columns.len(), 1, "a hidden column leaves the list");
    assert_eq!(g.cell(0, 1), "95", "its cells kept");
    let csv = std::env::temp_dir().join(format!("phai-grid-{}.csv", std::process::id()));
    os.as_program(|| g.export_csv(&csv).unwrap());
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "\u{feff}ชื่อ\r\nสมหญิง\r\nสมชาย\r\n");
    let _ = std::fs::remove_file(&csv);
    os.as_program(|| g.rows_remove_at(0));
    assert_eq!(g.all_rows(), [vec!["สมชาย", "90"]]);
    // its own pages
    os.as_program(|| g.set_column(1, phai_ui::grid::Column::new()));
    os.as_program(|| g.set_page_size(25));
    os.as_program(|| g.fill(&(0..60).map(|i| vec![i.to_string(), String::new()]).collect::<Vec<_>>()));
    assert_eq!((g.page_count(), g.rows_count(), g.total_rows()), (3, 25, 60));
    os.as_program(|| g.set_page(2));
    assert_eq!((g.page(), g.rows_count(), g.cell(0, 0)), (2, 10, "50".to_string()));
    os.as_program(|| g.set_cell(0, 1, "แก้"));
    os.as_program(|| g.set_page(0));
    assert_eq!(g.all_rows()[50][1], "แก้", "a change on a page kept in every row");
}

#[test]
fn a_tree_of_accounts() {
    use phai_ui::ctl::TreeView;
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let t = *os.form().get("accounts").expect("the tree");
    assert_eq!(t.kind, phai_surface::Kind::List, "TreeView: phai-surface's list, no header");
    let words = |os: &phai_ui_os::Os| first_words(os, "accounts");
    assert_eq!(words(&os), ["บัญชีธนาคาร", "ออมทรัพย์", "กระแสรายวัน", "บัตร", "บัตรเครดิต"], "the form's lines, opened (ExpandAll)");
    let l = &os.live().lists["accounts"];
    assert!(l.columns.is_empty() && phai_surface::list::head_h(l) == 0, "no header");
    assert_eq!((l.rows[0].depth, l.rows[1].depth, l.rows[0].fold, l.rows[1].fold), (0, 1, Some(true), None));
    let r = rect_of(&os, "accounts");
    let row = |os: &phai_ui_os::Os, i: usize| {
        let l = &os.live().lists["accounts"];
        phai_surface::list::geo(r, l).cell(l.top, i)
    };
    // a node clicked: AfterSelect, the program reads its words
    let c = row(&os, 2);
    phai_ui::drawn::click(&mut os, c.x + 90, c.y + c.h / 2);
    assert_eq!(os.live().text["status"], "กระแสรายวัน");
    assert_eq!(os.live().text["account"], "กระแสรายวัน");
    picture(&mut os, "tree-1");
    // its ▾ clicked: closed, the rows under it gone, the choice comes up to it
    let c = row(&os, 0);
    let first = phai_surface::list::tree_parts(&os.live().lists["accounts"], &os.live().lists["accounts"].rows[0], c, c);
    phai_ui::drawn::click(&mut os, first.fold.x + first.fold.w / 2, first.fold.y + first.fold.h / 2);
    assert_eq!(words(&os), ["บัญชีธนาคาร", "บัตร", "บัตรเครดิต"]);
    assert_eq!(os.live().lists["accounts"].rows[0].fold, Some(false));
    assert_eq!(os.live().text["status"], "บัญชีธนาคาร", "the node closed over the chosen one is chosen");
    // a double-click on บัตร closes it too
    let c = row(&os, 1);
    phai_ui::drawn::click(&mut os, c.x + 90, c.y + c.h / 2);
    phai_ui::drawn::click(&mut os, c.x + 90, c.y + c.h / 2);
    assert_eq!(words(&os), ["บัญชีธนาคาร", "บัตร"]);
    picture(&mut os, "tree-2-closed");

    // the program's own calls, as on Windows: nodes by the thousand, made into rows once
    let h = (1..200).map(phai_ui::win::HWND).find(|h| phai_ui::ctl::Control::client_size(TreeView(*h)) == (180, 168)).expect("the tree's handle");
    let tv = TreeView(h);
    let t0 = std::time::Instant::now();
    let (top, deep) = os.as_program(|| {
        tv.nodes_clear();
        let top = tv.nodes_add("ทั้งหมด");
        for i in 0..20_000 {
            tv.nodes_add_under(top, &format!("รายการ {i}"));
        }
        // a tree five hundred deep
        let mut deep = top;
        for i in 0..500 {
            deep = tv.nodes_add_under(deep, &format!("ชั้น {i}"));
        }
        (top, deep)
    });
    eprintln!("20,500 nodes added in {:?}", t0.elapsed());
    assert!(t0.elapsed() < std::time::Duration::from_secs(3), "never a walk of the tree a node");
    assert_eq!(words(&os), ["ทั้งหมด"], "closed: only the top node");
    os.as_program(|| tv.select(deep));
    assert_eq!(os.live().lists["accounts"].rows.len(), 1 + 20_000 + 500, "every node over it opened, so it is seen");
    assert_eq!(os.as_program(|| tv.selected_text()), Some("ชั้น 499".to_string()));
    assert!(os.live().lists["accounts"].top > 20_000, "scrolled to it");
    assert_eq!(os.live().text["status"], "ชั้น 499", "AfterSelect from the program's select, as on Windows");
    let _ = phai_ui::drawn::picture(&mut os, None);
    assert_eq!(os.as_program(|| tv.children(top)).len(), 20_001);
    let second = os.as_program(|| tv.children(top))[20_000];
    os.as_program(|| tv.remove(second));
    assert_eq!(os.live().lists["accounts"].rows.len(), 1 + 20_000, "the node and every node under it");
    assert_eq!(os.as_program(|| tv.selected_node()), None, "the chosen one went with it");
    assert_eq!(os.as_program(|| tv.node_text(deep)), "", "a node taken away has no words");
    os.as_program(|| tv.collapse_all());
    assert_eq!(words(&os), ["ทั้งหมด"]);
    os.as_program(|| tv.set_nodes(&["ก", "  ข", "    ค", "ง"]));
    os.as_program(|| tv.expand_all());
    assert_eq!(os.live().lists["accounts"].rows.iter().map(|r| (r.words.as_str(), r.depth)).collect::<Vec<_>>(), [("ก", 0), ("ข", 1), ("ค", 2), ("ง", 0)]);
}

#[test]
fn a_split_container_s_bar_and_panes() {
    use phai_ui::ctl::SplitContainer;
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let c = *os.form().get("halves").expect("the split container");
    assert!(c.kind == phai_surface::Kind::Panel && c.is("split"));
    let s = os.live().splits["halves"].clone();
    assert_eq!((s.vertical, s.distance, s.first.as_slice(), s.second.as_slice()), (true, 180, &["accounts".to_string()][..], &["entries".to_string()][..]));
    let (r, tree, grid) = (rect_of(&os, "halves"), rect_of(&os, "accounts"), rect_of(&os, "entries"));
    assert_eq!((tree.x, tree.w, grid.x, grid.right()), (r.x, 180, r.x + 184, r.right()), "each pane's control fills it, as designed");

    // the bar dragged 100 to the right: the tree grows, the grid shrinks and moves, SplitterMoved once let go
    let bar = phai_surface::split::bar_rect(r, &os.live().splits["halves"]).expect("a bar");
    let (x, y) = (bar.x + bar.w / 2, bar.y + bar.h / 2);
    assert_eq!(phai_ui::drawn::cursor_at(&os, phai_surface::Rect::new(0, 0, os.form().size[0], os.form().size[1]), x, y), phai_surface::Cursor::EwResize);
    phai_ui::drawn::drag(&mut os, (x, y), (x + 100, y), 4, false);
    assert_eq!(os.live().splits["halves"].distance, 280);
    let (tree, grid) = (rect_of(&os, "accounts"), rect_of(&os, "entries"));
    assert_eq!((tree.w, grid.x, grid.right()), (280, r.x + 284, r.right()));
    assert_eq!(os.live().text["status"], "บัญชีกว้าง 280", "SplitterMoved: the program reads SplitterDistance");
    picture(&mut os, "split-1-dragged");
    // past the edge: each pane keeps its least room
    let bar = phai_surface::split::bar_rect(r, &os.live().splits["halves"]).expect("a bar");
    phai_ui::drawn::drag(&mut os, (bar.x + 2, y), (5000, y), 2, false);
    assert_eq!(os.live().splits["halves"].distance, r.w - phai_surface::split::BAR - phai_surface::split::MIN);
    // the window wider: the grid's pane takes it, the bar stays
    let wide = phai_surface::Rect::new(0, 0, os.form().size[0] + 200, os.form().size[1]);
    let f = *os.form();
    let rects = f.layout_live(wide, os.live());
    let at = |id: &str| f.controls.iter().position(|c| c.id == id).unwrap();
    assert_eq!(rects[at("accounts")].w, os.live().splits["halves"].distance);
    assert_eq!(rects[at("entries")].right(), rects[at("halves")].right());

    // the program's own: SplitterDistance, and the first pane folded away from the menu
    let h = (1..200).map(phai_ui::win::HWND).find(|h| phai_ui::ctl::Control::client_size(SplitContainer(*h)) == (624, 168)).expect("its handle");
    let sc = SplitContainer(h);
    os.as_program(|| sc.set_splitter_distance(200));
    assert_eq!((os.as_program(|| sc.splitter_distance()), os.as_program(|| sc.is_vertical())), (200, true));
    os.as_program(|| sc.set_splitter_distance(-50));
    assert_eq!(os.as_program(|| sc.splitter_distance()), 0, "never less than nothing");
    os.as_program(|| sc.set_splitter_distance(180));
    let area = phai_surface::Rect::new(0, 0, f.size[0], f.size[1]);
    let view_title = (0..area.w).step_by(4).find_map(|x| f.bar_hit(area, os.live(), x, 15).filter(|h| h.2 == "m1").map(|h| h.3)).expect("its title");
    phai_ui::drawn::click(&mut os, view_title.x + view_title.w / 2, view_title.y + view_title.h / 2);
    let (mx, my) = menu_row(&os, "accounts_toggled");
    phai_ui::drawn::click(&mut os, mx, my);
    assert!(os.as_program(|| sc.panel1_collapsed()), "Panel1Collapsed");
    let (tree, grid) = (rect_of(&os, "accounts"), rect_of(&os, "entries"));
    assert_eq!((tree.w, tree.h), (0, 0), "the tree laid out to nothing");
    assert_eq!((grid.x, grid.w), (r.x, r.w), "the grid takes the whole");
    assert!(phai_surface::split::bar_rect(r, &os.live().splits["halves"]).is_none(), "no bar to drag");
    picture(&mut os, "split-2-collapsed");
    os.as_program(|| sc.set_panel2_collapsed(true));
    assert!(!os.as_program(|| sc.panel1_collapsed()) && os.as_program(|| sc.panel2_collapsed()), "one collapsed at a time");
    assert_eq!(rect_of(&os, "accounts").w, r.w);
    os.as_program(|| sc.set_panel2_collapsed(false));
    assert_eq!(rect_of(&os, "accounts").w, 180, "back as it was");
}

#[test]
fn a_toolbar_under_the_menu_bar() {
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let form = *os.form();
    let tool = |id: &str| format!("{}{id}", phai_ui::menu::TOOL);
    // a row of flat buttons under the bar, above the controls (the designer left the toolbar's room)
    let ids: Vec<&str> = form.controls.iter().filter(|c| c.is("tool")).map(|c| c.id).collect();
    assert_eq!(ids, [tool("import_clicked"), tool("export_clicked"), tool("print_clicked"), tool("status_toggled")]);
    let open = form.get(&tool("import_clicked")).unwrap();
    assert_eq!((open.bounds[1], open.bounds[3], open.image, open.text), (phai_ui::menu::BAR_H + 2, phai_ui::menu::TOOL_H - 4, "file-open", ""), "Phai's icon for the glyph, no words");
    assert_eq!(form.get(&tool("print_clicked")).unwrap().image, "print", "the glyph's own name when Phai has that icon");
    let status = form.get(&tool("status_toggled")).unwrap();
    assert_eq!((status.image, status.text), ("", "แถบสถานะ"), "no icon like it: its words");
    let pages = rect_of(&os, "pages");
    assert!(pages.y >= phai_ui::menu::BAR_H + phai_ui::menu::TOOL_H, "the controls under the toolbar");
    // greyed from the start; a button that stays down is down with its menu item
    assert!(os.live().off.contains(&tool("print_clicked")));
    assert!(os.live().checked.contains(&tool("status_toggled")));
    picture(&mut os, "toolbar-1");

    // greyed: nothing; usable (the program's set_item_enabled): its method, as a menu item's
    let r = rect_of(&os, &tool("print_clicked"));
    phai_ui::drawn::click(&mut os, r.x + r.w / 2, r.y + r.h / 2);
    assert_ne!(os.live().text.get("status").map(String::as_str), Some("พิมพ์แล้ว"));
    os.as_program(|| phai_ui::menu::set_item_enabled(phai_ui::win::HWND(1), "print_clicked", true));
    assert!(!os.live().off.contains(&tool("print_clicked")), "usable now");
    phai_ui::drawn::click(&mut os, r.x + r.w / 2, r.y + r.h / 2);
    assert_eq!(os.live().text["status"], "พิมพ์แล้ว");
    // the button that stays down: up, its menu item's tick with it, the status bar hidden by the program
    let r = rect_of(&os, &tool("status_toggled"));
    phai_ui::drawn::click(&mut os, r.x + r.w / 2, r.y + r.h / 2);
    assert!(!os.live().checked.contains(&tool("status_toggled")));
    assert!(!os.menu_named("m1").unwrap()[0].checked, "the menu item's tick went with it");
    assert!(os.live().hidden.contains("status"));
    picture(&mut os, "toolbar-2-up");
    // and from the menu: the button down again
    let area = phai_surface::Rect::new(0, 0, form.size[0], form.size[1]);
    let view_title = (0..area.w).step_by(4).find_map(|x| form.bar_hit(area, os.live(), x, 15).filter(|h| h.2 == "m1").map(|h| h.3)).expect("its title");
    phai_ui::drawn::click(&mut os, view_title.x + view_title.w / 2, view_title.y + view_title.h / 2);
    let (x, y) = menu_row(&os, "status_toggled");
    phai_ui::drawn::click(&mut os, x, y);
    assert!(os.live().checked.contains(&tool("status_toggled")));
}

/// The ledger's second window: เพิ่มรายการ... opens a window of its own over the main one (`show_dialog_for`); the
/// main window takes no clicks while it is open; a box over the dialog waits for its answer there; Enter is its
/// OK (AcceptButton), Escape its Cancel (CancelButton); OK's answer adds the row to the main window's grid.
#[test]
fn a_second_window_over_the_ledger() {
    use phai_ui::drawn::Key;
    use std::sync::atomic::{AtomicUsize, Ordering};
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let times = std::sync::Arc::new(AtomicUsize::new(0));
    let dialog = move |os: &mut phai_ui_os::Os| {
        assert_eq!((os.form().name, os.form().title), ("EntryDialog", "เพิ่มรายการ"));
        assert!(!os.waiting(), "the dialog itself takes clicks");
        let set = |os: &mut phai_ui_os::Os, id: &str, words: &str| {
            os.live_mut().edits.get_mut(id).expect("a box").text = words.into();
            os.typed(id);
        };
        if times.fetch_add(1, Ordering::SeqCst) == 0 {
            set(os, "what", "กาแฟ");
            set(os, "amount", "สี่สิบห้า");
            picture(os, "9-dialog");
            // Enter: OK, whose method finds no number and asks over the dialog, the dialog staying open
            os.key(Key::Enter);
            assert!(os.waiting(), "a box over the dialog waits for its answer");
            assert_eq!(os.live().dialog.as_ref().map(|d| d.message.as_str()), Some("จำนวนต้องเป็นตัวเลข"));
            picture(os, "10-dialog-box");
            phai_ui::drawn::key(os, Key::Enter, None);
            assert!(!os.waiting() && os.live().dialog.is_none() && !os.closing(), "answered, the dialog still open");
            set(os, "amount", "-45.5");
            let ok = *os.form().get("ok").expect("OK");
            os.clicked(&ok);
        } else {
            // Escape: Cancel
            os.key(Key::Escape);
        }
        assert!(os.closing(), "its answer closes it");
    };
    let ended = phai_ui_os::run_with_windows(
        |os| {
            let wait = |os: &mut phai_ui_os::Os| {
                let t = std::time::Instant::now();
                while os.waiting() {
                    assert!(t.elapsed().as_secs() < 5, "the dialog closed");
                    os.tick();
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
            };
            let rows = first_words(os, "entries").len();
            os.menu("add_entry");
            assert!(os.waiting() && os.inert(), "the main window waits under its dialog, taking no clicks");
            picture(os, "11-under-dialog");
            wait(os);
            assert_eq!(os.live().text["status"], "เพิ่ม กาแฟ");
            let words = first_words(os, "entries");
            assert_eq!((words.len(), words.last().map(String::as_str)), (rows + 1, Some("กาแฟ")), "OK's answer, a row more");
            os.menu("add_entry");
            wait(os);
            assert_eq!(os.live().text["status"], "ไม่ได้เพิ่ม");
            assert_eq!(first_words(os, "entries").len(), rows + 1, "Cancel adds nothing");
            "closed"
        },
        dialog,
    );
    assert_eq!(ended, "closed");
}
