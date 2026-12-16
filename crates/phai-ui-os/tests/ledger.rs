//! A Windows form on Linux with what step ล2 of docs/linux-plan.md brings (pages, menus, dialogs that
//! wait, files, a grid, a tree, a split container): the form `ledger/main_window.phf`, the code Studio
//! writes for Linux from it (`ledger/os/main_window_ui.rs`, kept in step by phai-form's test) and the
//! program's own code (`ledger/main_window.rs`, the same on Windows), used through phai-app's `Program`.
//!
//! `PHAI_PICTURE=out.png cargo test -p phai-ui-os --test ledger`: the window drawn, at each step.

extern crate phai_ui_os as phai_ui;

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
    assert_eq!(form.size, [640, 560 + phai_ui::menu::BAR_H]);
    assert_eq!(form.get("pages").map(|c| c.bounds[1]), Some(8 + phai_ui::menu::BAR_H));
    let file = os.menu_named("m0").expect("the first menu");
    let ids: Vec<&str> = file.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["import_clicked", "export_clicked", "folder_clicked", "", "exit_clicked"], "a line between");
    assert_eq!(file[1].keys, "Ctrl+E");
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
