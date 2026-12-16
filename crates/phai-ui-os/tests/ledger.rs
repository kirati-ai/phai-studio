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
    assert!(bar.is("menubar") && bar.bounds == [0, 0, 560, phai_ui::menu::BAR_H]);
    assert_eq!(bar.text, "m0 | แฟ้ม\nm1 | มุมมอง", "Windows' & taken out");
    assert_eq!(form.size, [560, 400 + phai_ui::menu::BAR_H]);
    assert_eq!(form.get("pages").map(|c| c.bounds[1]), Some(8 + phai_ui::menu::BAR_H));
    let file = os.menu_named("m0").expect("the first menu");
    let ids: Vec<&str> = file.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["export_clicked", "", "exit_clicked"], "a line between");
    assert_eq!(file[0].keys, "Ctrl+E");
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

    // its shortcut, from anywhere in the window
    os.status_toggled_back();
    phai_ui::drawn::key(&mut os, phai_ui::drawn::Key::Ctrl('e', false), None);
    assert_eq!(os.live().text["status"], "ส่งออก");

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
    assert_eq!(os.live().text["balance"], "ยอดคงเหลือ 0 บาท");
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
