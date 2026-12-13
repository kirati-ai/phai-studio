//! Dragging words from one control to another - WinForms' `DoDragDrop` and a DragDrop event on
//! the control it lands on. A program starts it in a control's MouseDown (or MouseMove); the
//! words follow the pointer in a small label; a control that hears its DragDrop event takes them
//! (`e.text`, `e.source`), anything else shows the "no" pointer and lets them fall. Files from
//! Explorer come to the same event as `e.files`.
//!
//! Out of the program (docs/events.md "Dragging things out"): [`drag_out`] gives words or files to
//! any program that takes a drop (Explorer, a mail, an editor) through the shell's own data object
//! and drag loop, with Windows' picture of what is dragged; [`do_drag_drop`] hands over to it when
//! the pointer leaves the program's windows with the button still held.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi;
use windows::Win32::UI::Input::KeyboardAndMouse as km;
use windows::Win32::UI::WindowsAndMessaging as wm;

use crate::events::{self, FileDropEventArgs};
use crate::win::{self, wide};

thread_local! {
    static GHOST_TEXT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

extern "system" fn ghost_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == wm::WM_PAINT {
        unsafe {
            let mut ps = Gdi::PAINTSTRUCT::default();
            let dc = Gdi::BeginPaint(h, &mut ps);
            let mut r = RECT::default();
            let _ = wm::GetClientRect(h, &mut r);
            let th = crate::theme::current();
            let accent = th.var_color("--accent").unwrap_or(crate::theme::Color::rgb(0x12, 0x85, 0x5f));
            win::fill(dc, &r, accent);
            let f = win::font(h, 0, false);
            let old = Gdi::SelectObject(dc, f.into());
            Gdi::SetBkMode(dc, Gdi::TRANSPARENT);
            Gdi::SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let mut t = wide(&GHOST_TEXT.with(|g| g.borrow().clone()));
            let n = t.len().saturating_sub(1);
            let mut tr = RECT { left: r.left + win::px(h, 8), ..r };
            crate::win::draw_text_w(dc, &mut t[..n], &mut tr, Gdi::DT_SINGLELINE | Gdi::DT_VCENTER | Gdi::DT_NOPREFIX | Gdi::DT_END_ELLIPSIS);
            Gdi::SelectObject(dc, old);
            let _ = Gdi::DeleteObject(f.into());
            let _ = Gdi::EndPaint(h, &ps);
        }
        return LRESULT(0);
    }
    win::def(h, msg, w, l)
}

/// The control under screen point `p` that takes a drop: (its form, its id), and the control.
fn target_at(p: POINT, ghost: HWND) -> Option<(HWND, (HWND, i32))> {
    let mut h = unsafe { wm::WindowFromPoint(p) };
    if h == ghost {
        return None;
    }
    // A list's header or a combo's box: the control they belong to.
    while !h.is_invalid() {
        if let Some(t) = events::drop_target(h) {
            return Some((h, t));
        }
        h = unsafe { wm::GetParent(h) }.unwrap_or_default();
    }
    None
}

/// Drags `text` from `source` until the mouse button is let go: true when a control took it.
/// Esc gives it up. Call it from the source's MouseDown.
pub fn do_drag_drop(source: impl Into<HWND>, text: &str) -> bool {
    let source: HWND = source.into();
    GHOST_TEXT.with(|g| *g.borrow_mut() = text.to_string());
    let class = win::register("PhaiDragGhost", Some(ghost_proc), None);
    let ex = wm::WS_EX_LAYERED | wm::WS_EX_TRANSPARENT | wm::WS_EX_TOOLWINDOW | wm::WS_EX_NOACTIVATE | wm::WS_EX_TOPMOST;
    let ghost = unsafe { wm::CreateWindowExW(ex, PCWSTR(class.as_ptr()), PCWSTR::null(), wm::WS_POPUP, 0, 0, 10, 10, None, None, Some(win::instance()), None) }.unwrap_or_default();
    // As wide as its words, up to a limit.
    let width = unsafe {
        let dc = Gdi::GetDC(Some(ghost));
        let f = win::font(ghost, 0, false);
        let old = Gdi::SelectObject(dc, f.into());
        let w = wide(text);
        let mut s = SIZE::default();
        let _ = Gdi::GetTextExtentPoint32W(dc, &w[..w.len().saturating_sub(1)], &mut s);
        Gdi::SelectObject(dc, old);
        let _ = Gdi::DeleteObject(f.into());
        Gdi::ReleaseDC(Some(ghost), dc);
        (s.cx + win::px(ghost, 16)).min(win::px(ghost, 320))
    };
    let height = win::px(ghost, 24);
    unsafe {
        let _ = wm::SetLayeredWindowAttributes(ghost, COLORREF(0), 210, wm::LWA_ALPHA);
        km::SetCapture(ghost);
    }
    let (no, yes) = unsafe { (wm::LoadCursorW(None, wm::IDC_NO).ok(), wm::LoadCursorW(None, wm::IDC_ARROW).ok()) };
    let mut over: Option<(HWND, (HWND, i32))> = None;
    let mut dropped = false;
    let mut msg = wm::MSG::default();
    loop {
        if !unsafe { wm::GetMessageW(&mut msg, None, 0, 0) }.as_bool() {
            unsafe { wm::PostQuitMessage(msg.wParam.0 as i32) };
            break;
        }
        match msg.message {
            wm::WM_MOUSEMOVE => {
                let mut p = POINT::default();
                unsafe {
                    let _ = wm::GetCursorPos(&mut p);
                }
                // over another program's window: the words go on as Windows drags them
                if !ours(p, ghost) {
                    unsafe {
                        let _ = km::ReleaseCapture();
                        let _ = wm::DestroyWindow(ghost);
                    }
                    return drag_out(source, DragOut::Text(text));
                }
                unsafe {
                    let _ = wm::SetWindowPos(ghost, Some(wm::HWND_TOPMOST), p.x + win::px(ghost, 14), p.y + win::px(ghost, 10), width, height, wm::SWP_NOACTIVATE | wm::SWP_SHOWWINDOW);
                }
                over = target_at(p, ghost).filter(|(h, _)| *h != source);
                unsafe {
                    wm::SetCursor(if over.is_some() { yes } else { no });
                }
            }
            wm::WM_LBUTTONUP => {
                if let Some((_, (form, id))) = over {
                    let a = FileDropEventArgs { files: Vec::new(), text: Some(text.to_string()), source: Some(source) };
                    events::raise(form, id, events::DRAG_DROP, &a);
                    dropped = true;
                }
                break;
            }
            wm::WM_KEYDOWN if msg.wParam.0 == 0x1B => break,
            wm::WM_CAPTURECHANGED => break,
            _ => unsafe {
                let _ = wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            },
        }
        if unsafe { km::GetCapture() } != ghost {
            break;
        }
    }
    unsafe {
        let _ = km::ReleaseCapture();
        let _ = wm::DestroyWindow(ghost);
    }
    dropped
}

/// Whether screen point `p` is over a window of this program (the ghost aside): a drag that leaves
/// them goes on through Windows ([`drag_out`]).
fn ours(p: POINT, ghost: HWND) -> bool {
    let h = unsafe { wm::WindowFromPoint(p) };
    if h.is_invalid() || h == ghost {
        return true;
    }
    let mut pid = 0;
    unsafe { wm::GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == std::process::id()
}

/// What [`drag_out`] gives: words (a link is words), or files by their full paths.
#[derive(Clone, Copy, Debug)]
pub enum DragOut<'a> {
    Text(&'a str),
    Files(&'a [std::path::PathBuf]),
}

/// Drags `what` out of the program from `source` until the button is let go, as Windows drags
/// (the picture under the pointer, the "+" of a copy, Esc gives it up): Explorer, a mail or an
/// editor takes it. True when something took it. Files are offered to copy or to link, never to
/// move (a drop never takes the program's file away). Call it while the button is held (MouseDown,
/// or MouseMove once it has moved a little).
pub fn drag_out(source: impl Into<HWND>, what: DragOut) -> bool {
    use windows::Win32::System::Ole::{OleInitialize, DROPEFFECT_COPY, DROPEFFECT_LINK};
    let source: HWND = source.into();
    // OLE on the window's thread (S_FALSE: already); a drag needs it, not COM alone
    unsafe {
        let _ = OleInitialize(None);
    }
    let Some(data) = data_object(what) else { return false };
    let effects = match what {
        DragOut::Text(_) => DROPEFFECT_COPY,
        DragOut::Files(_) => DROPEFFECT_COPY | DROPEFFECT_LINK,
    };
    match unsafe { windows::Win32::UI::Shell::SHDoDragDrop(Some(source), &data, None, effects) } {
        Ok(effect) => effect.0 != 0,
        Err(_) => false,
    }
}

/// The shell's data object holding `what`: CF_UNICODETEXT for words; for files the shell's own
/// (CF_HDROP and the shell's list of items, what Explorer reads). None when a file is not there.
pub fn data_object(what: DragOut) -> Option<windows::Win32::System::Com::IDataObject> {
    use windows::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::UI::Shell as shell;
    match what {
        DragOut::Text(text) => unsafe {
            let data: IDataObject = shell::SHCreateDataObject(None, None, None).ok()?;
            let w: Vec<u16> = text.encode_utf16().chain([0]).collect();
            let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2).ok()?;
            let p = GlobalLock(mem) as *mut u16;
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            let _ = GlobalUnlock(mem);
            let format = FORMATETC { cfFormat: 13, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }; // CF_UNICODETEXT
            let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: mem }, pUnkForRelease: std::mem::ManuallyDrop::new(None) };
            // the data object owns the memory from here
            data.SetData(&format, &medium, true).ok()?;
            Some(data)
        },
        DragOut::Files(files) if files.is_empty() => None,
        DragOut::Files(files) => unsafe {
            let mut lists = Vec::with_capacity(files.len());
            for f in files {
                let path: Vec<u16> = f.as_os_str().encode_wide_lossy();
                let mut pidl = std::ptr::null_mut();
                if shell::SHParseDisplayName(windows::core::PCWSTR(path.as_ptr()), None, &mut pidl, 0, None).is_err() || pidl.is_null() {
                    lists.iter().for_each(|p| shell::ILFree(Some(*p)));
                    return None;
                }
                lists.push(pidl as *const shell::Common::ITEMIDLIST);
            }
            let items = shell::SHCreateShellItemArrayFromIDLists(&lists);
            lists.iter().for_each(|p| shell::ILFree(Some(*p)));
            let data: IDataObject = items.ok()?.BindToHandler(None, &shell::BHID_DataObject).ok()?;
            Some(data)
        },
    }
}

/// A path as Windows' wide string, ended by a zero.
trait WideLossy {
    fn encode_wide_lossy(&self) -> Vec<u16>;
}

impl WideLossy for std::ffi::OsStr {
    fn encode_wide_lossy(&self) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        self.encode_wide().chain([0]).collect()
    }
}

/// For checking: what dropping `text` from `source` on the control at screen point `p` does - the
/// drop as the mouse would make it, without the mouse.
pub fn drop_at(source: HWND, text: &str, p: POINT) -> bool {
    match target_at(p, HWND::default()).filter(|(h, _)| *h != source) {
        Some((_, (form, id))) => {
            let a = FileDropEventArgs { files: Vec::new(), text: Some(text.to_string()), source: Some(source) };
            events::raise(form, id, events::DRAG_DROP, &a);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    /// What a drag out of the program carries, read back as the program that takes it reads it:
    /// the words as CF_UNICODETEXT (Thai whole), files as CF_HDROP in their order; a file not
    /// there gives nothing to drag.
    #[test]
    fn words_and_files_dragged_out_are_what_another_program_reads() {
        use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
        let format = |cf: u16| FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        unsafe {
            let _ = windows::Win32::System::Ole::OleInitialize(None);
            let data = super::data_object(super::DragOut::Text("ไผ่ Phai https://phai.example/")).unwrap();
            let m = data.GetData(&format(13)).unwrap();
            let p = GlobalLock(m.u.hGlobal) as *const u16;
            let n = (0..).take_while(|&i| *p.add(i) != 0).count();
            assert_eq!(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)), "ไผ่ Phai https://phai.example/");
            let _ = GlobalUnlock(m.u.hGlobal);

            let dir = std::env::temp_dir().join(format!("phai-drag-out-{}", std::process::id()));
            std::fs::create_dir_all(dir.join("sub")).unwrap();
            let files = [dir.join("รายงาน.txt"), dir.join("sub").join("b.csv")];
            for f in &files {
                std::fs::write(f, "x").unwrap();
            }
            let data = super::data_object(super::DragOut::Files(&files)).unwrap();
            let m = data.GetData(&format(15)).unwrap(); // CF_HDROP
            let drop = HDROP(GlobalLock(m.u.hGlobal));
            let count = DragQueryFileW(drop, u32::MAX, None);
            let got: Vec<std::path::PathBuf> = (0..count)
                .map(|i| {
                    let mut buf = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                    let n = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
                    std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n]))
                })
                .collect();
            let _ = GlobalUnlock(m.u.hGlobal);
            assert_eq!(got, files);
            assert!(super::data_object(super::DragOut::Files(&[dir.join("not-there.txt")])).is_none());
            assert!(super::data_object(super::DragOut::Files(&[])).is_none());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
