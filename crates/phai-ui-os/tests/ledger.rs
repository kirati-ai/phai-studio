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
