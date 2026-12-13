//! `phai-sample` run for real: the mouse's side buttons and the keyboard's browser keys
//! (WM_APPCOMMAND, as Windows sends them to the control with the focus) reach the form's
//! `app_command` method from a control inside it; one it does not handle goes on to Windows.
//! `cargo test -p phai-sample --test side_button -- --ignored`

use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging as wm;

const WM_APPCOMMAND: u32 = 0x0319;
const FAPPCOMMAND_MOUSE: isize = 0x8000;

/// The sample opens one window at a time (its `another_instance`): its tests take turns.
static ONE_SAMPLE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The program's main window, once it is there.
fn main_window(pid: u32) -> Option<HWND> {
    struct Look {
        pid: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let look = unsafe { &mut *(l.0 as *mut Look) };
        let mut pid = 0;
        unsafe { wm::GetWindowThreadProcessId(h, Some(&mut pid)) };
        let mut buf = [0u16; 64];
        let n = unsafe { wm::GetClassNameW(h, &mut buf) } as usize;
        if pid == look.pid && String::from_utf16_lossy(&buf[..n]) == "Phai.MainWindow" && unsafe { wm::IsWindowVisible(h).as_bool() } {
            look.found = Some(h);
            return false.into();
        }
        true.into()
    }
    let mut look = Look { pid, found: None };
    let start = Instant::now();
    while look.found.is_none() && start.elapsed() < Duration::from_secs(15) {
        unsafe {
            let _ = wm::EnumWindows(Some(each), LPARAM(&mut look as *mut Look as isize));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    look.found
}

fn title(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { wm::GetWindowTextW(h, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// What Windows sends: to the control, which passes it up to its window.
fn press(control: HWND, command: isize) -> isize {
    unsafe { wm::SendMessageW(control, WM_APPCOMMAND, Some(WPARAM(control.0 as usize)), Some(LPARAM((command | FAPPCOMMAND_MOUSE) << 16))).0 }
}

#[test]
#[ignore = "runs the program and shows its window for a moment"]
fn side_buttons_reach_the_form_from_a_control() {
    let _turn = ONE_SAMPLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_phai-sample")).spawn().unwrap();
    let result = std::panic::catch_unwind(|| {
        let main = main_window(child.id()).expect("the window opens");
        let edit: Vec<u16> = "Edit\0".encode_utf16().collect();
        let control = unsafe { wm::FindWindowExW(Some(main), None, PCWSTR(edit.as_ptr()), PCWSTR::null()) }.expect("a text box in it");
        assert_eq!(title(main), "Customers");
        assert_eq!(press(control, 1), 1, "back: the form did it");
        assert_eq!(title(main), "Customers - back");
        assert_eq!(press(control, 2), 1, "forward");
        assert_eq!(title(main), "Customers - forward");
        // refresh: the form's method hears it and leaves it; Windows has it (nothing changes here)
        press(control, 3);
        assert_eq!(title(main), "Customers - forward");
    });
    let _ = child.kill();
    let _ = child.wait();
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
}

/// ClipboardChanged: words copied by another program reach the window's method.
#[test]
#[ignore = "runs the program and shows its window for a moment; puts words on the clipboard"]
fn a_copy_in_another_program_reaches_the_form() {
    let _turn = ONE_SAMPLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_phai-sample")).spawn().unwrap();
    let result = std::panic::catch_unwind(|| {
        let main = main_window(child.id()).expect("the window opens");
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(title(main), "Customers");
        phai_ui::app::set_clipboard_text("Phai sample: copied from the test");
        let start = Instant::now();
        while title(main) != "Customers - copied" && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(title(main), "Customers - copied");
    });
    let _ = child.kill();
    let _ = child.wait();
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
}

/// AnotherInstance: the sample started again gives its arguments to the window already open and
/// ends; that window says what it was given.
#[test]
#[ignore = "runs the program twice and shows its window for a moment"]
fn a_second_copy_hands_over_to_the_window_open() {
    let _turn = ONE_SAMPLE.lock().unwrap_or_else(|e| e.into_inner());
    let mut first = std::process::Command::new(env!("CARGO_BIN_EXE_phai-sample")).spawn().unwrap();
    let result = std::panic::catch_unwind(|| {
        let main = main_window(first.id()).expect("the window opens");
        std::thread::sleep(Duration::from_millis(300));
        let started = Instant::now();
        let second = std::process::Command::new(env!("CARGO_BIN_EXE_phai-sample")).args(["ไฟล์ ใหม่.txt", "--x"]).status().unwrap();
        assert!(second.success(), "the second copy ended by itself");
        assert!(started.elapsed() < Duration::from_secs(5), "and at once: {:?}", started.elapsed());
        let start = Instant::now();
        while !title(main).starts_with("Customers - again") && start.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(title(main), "Customers - again: ไฟล์ ใหม่.txt --x");
    });
    let _ = first.kill();
    let _ = first.wait();
    if let Err(e) = result {
        std::panic::resume_unwind(e);
    }
}
