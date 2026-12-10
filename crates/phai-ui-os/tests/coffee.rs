//! A Windows form on Linux, used as a person would: the form `coffee/main_window.phf`, the code
//! Studio writes for Linux from it (`coffee/os/main_window_ui.rs`, kept in step by phai-form's
//! test) and the program's own code (`coffee/main_window.rs`, the same on Windows), clicked and
//! typed into through phai-app's `Program`, as its window does.
//!
//! `PHAI_PICTURE=out.png cargo test -p phai-ui-os --test coffee`: the window drawn, at each step.

extern crate phai_ui_os as phai_ui;

#[path = "coffee/main_window.rs"]
mod main_window;
#[path = "coffee/os/main_window_ui.rs"]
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

fn type_in(os: &mut phai_ui_os::Os, id: &str, words: &str) {
    os.live_mut().edits.entry(id.into()).or_default().text = words.into();
    os.typed(id);
}

#[test]
fn an_order_of_coffee() {
    main_window_ui::MainWindowUi::create(main_window::MainWindow::default());
    let mut os = phai_ui_os::Os::new();
    let form = *os.form();
    // the form as designed: its kinds, the status bar docked at the bottom of 420 x 420
    assert_eq!(form.title, "สั่งกาแฟ");
    let ids: Vec<&str> = form.controls.iter().map(|c| c.id).collect();
    assert_eq!(ids, ["hello", "name", "drink", "size", "hot", "iced", "sweet", "brew", "order", "clear", "status"]);
    assert_eq!(form.get("status").map(|c| c.bounds), Some([8, 394, 404, 26]), "its words in from the edges");
    assert_eq!(form.get("name").map(|c| c.text), Some("ชื่อของคุณ"), "a text box's hint");
    assert!(form.get("order").is_some_and(|c| c.is("primary")));
    // loaded: the combo and list chose their first lines, a line added to the list
    let live = os.live();
    assert_eq!(live.chosen_index("drink"), Some(0));
    assert_eq!(live.lists["size"].rows.len(), 4);
    assert_eq!(live.lists["size"].chosen, Some(1));
    assert!(live.checked.contains("hot") && !live.checked.contains("iced"), "the form's round choice");
    picture(&mut os, "1-opened");

    // no name: a message over the window, the order not made
    click(&mut os, "order");
    assert_eq!(os.live().dialog.as_ref().map(|d| d.message.as_str()), Some("กรุณาใส่ชื่อก่อนนะ"));
    assert_eq!(os.live().focus.as_deref(), Some("name"));
    picture(&mut os, "2-no-name");
    os.live_mut().dialog = None;

    // a choice in the combo, the iced round choice, less sugar
    os.live_mut().choose("drink", Some(2));
    click(&mut os, "drink");
    assert_eq!(os.live().text["status"], "เลือก อเมริกาโน่");
    click(&mut os, "iced");
    assert!(os.live().checked.contains("iced") && !os.live().checked.contains("hot"), "one of its group");
    click(&mut os, "iced");
    assert!(os.live().checked.contains("iced"), "clicked again it stays chosen");
    os.live_mut().checked.insert("sweet".into()); // as phai-app's click on a check box turns it
    click(&mut os, "sweet");
    assert_eq!(os.live().text["status"], "หวานน้อย");

    // a name, the order: brewing, the button not usable until the timer has filled the bar
    type_in(&mut os, "name", "รุ่ง");
    click(&mut os, "order");
    assert_eq!(os.live().text["status"], "กำลังชง อเมริกาโน่ เย็น กลาง ให้ รุ่ง");
    assert!(os.live().off.contains("order"));
    click(&mut os, "order");
    assert!(os.live().text["status"].starts_with("กำลังชง"), "a button not usable does nothing");
    assert!(os.busy(), "a timer runs: the window comes back soon");
    picture(&mut os, "3-brewing");
    let start = std::time::Instant::now();
    while os.live().off.contains("order") {
        assert!(start.elapsed() < std::time::Duration::from_secs(5), "ten ticks of 100 ms");
        std::thread::sleep(std::time::Duration::from_millis(20));
        os.tick();
    }
    assert!(start.elapsed() >= std::time::Duration::from_millis(900), "{:?}: not faster than its interval", start.elapsed());
    assert_eq!(os.live().text["hello"], "ได้แล้ว แก้วที่ 1");
    assert!((os.live().value["brew"] - 1.0).abs() < 1e-6, "the bar full");
    assert!(!os.busy(), "the timer stopped itself");
    picture(&mut os, "4-ready");

    // clear: the name gone, back to hot
    click(&mut os, "clear");
    assert_eq!(os.live().edits["name"].text, "");
    assert!(os.live().checked.contains("hot") && !os.live().checked.contains("iced") && !os.live().checked.contains("sweet"));
    assert_eq!(os.live().value["brew"], 0.0);
}
