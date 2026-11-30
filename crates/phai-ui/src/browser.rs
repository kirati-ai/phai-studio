//! A web page inside a window, as WinForms' WebView2 control: `kind = "browser"` in a form,
//! `url` the page it opens, `ui.<id>.navigate(...)` to open another.
//!
//! The page is Microsoft Edge WebView2. It is built only with this crate's `browser` feature,
//! which brings in Microsoft's WebView2 COM bindings (`webview2-com`); a program that does not
//! turn it on still compiles, and the control says in its place that the page cannot be shown.
//! The designer never opens a page: it shows the address in a frame ([`placeholder`]).
//!
//! WebView2 is loaded at run time, never at load time: `WebView2Loader.dll` is looked for beside
//! the program only (`LOAD_LIBRARY_SEARCH_APPLICATION_DIR`, so a copy planted elsewhere on the
//! search path is never picked up). A program whose loader or runtime is missing starts all the
//! same, and the control says why it shows nothing.
//!
//! The page starts once the window exists (a message the control posts to itself), never while
//! the form is still being built: making WebView2 pumps messages, and a form half made would get
//! them. Its data (cookies, cache) is kept under `%LOCALAPPDATA%\<program>\WebView2`, because the
//! default - beside the program - is not writable in Program Files.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi;
use windows::Win32::UI::WindowsAndMessaging as wm;

use crate::text::t;
use crate::win;

/// Posted by the control to itself once it exists: start the page.
const WM_START: u32 = wm::WM_APP + 0x0B10;

/// The notification code the parent hears (in WM_COMMAND's high word) when the page sent the
/// program a message - `window.chrome.webview.postMessage("...")` - which [`message`] then reads.
pub const MESSAGE_RECEIVED: u16 = 0x0B01;

struct Browser {
    /// The page asked for: opened when WebView2 is ready, or now if it already is.
    url: String,
    /// What the control says while there is no page: why, or the address in the designer.
    note: String,
    /// The one host whose certificate errors are accepted ([`allow_certificate_errors_for`]).
    trusted_host: Option<String>,
    /// What the page sent last ([`message`]).
    message: String,
    #[cfg(feature = "browser")]
    view: Option<engine::View>,
}

/// A browser control showing `url` (empty: a blank page).
pub fn browser(parent: HWND, id: i32, url: &str) -> HWND {
    let h = make(parent, id, url, String::new());
    unsafe {
        let _ = wm::PostMessageW(Some(h), WM_START, WPARAM(0), LPARAM(0));
    }
    h
}

/// What the designer draws for a browser control: its address in a frame, no page.
pub fn placeholder(parent: HWND, id: i32, url: &str) -> HWND {
    let note = if url.trim().is_empty() { t("Web page").to_string() } else { format!("{}: {}", t("Web page"), url.trim()) };
    make(parent, id, url, note)
}

fn make(parent: HWND, id: i32, url: &str, note: String) -> HWND {
    let class = win::register("PhaiBrowser", Some(proc_), None);
    let h = unsafe {
        wm::CreateWindowExW(
            Default::default(),
            PCWSTR(class.as_ptr()),
            PCWSTR::null(),
            wm::WS_CHILD | wm::WS_VISIBLE | wm::WS_CLIPSIBLINGS | wm::WS_CLIPCHILDREN | wm::WS_TABSTOP,
            0,
            0,
            10,
            10,
            Some(parent),
            Some(wm::HMENU(id as isize as *mut _)),
            Some(win::instance()),
            None,
        )
        .unwrap_or_default()
    };
    // Known to the library, as a split container is, so a form's id finds it (control_by_id).
    win::register_kind(h, win::Kind::Group);
    win::set_state(
        h,
        Box::new(Browser {
            url: url.trim().to_string(),
            note,
            trusted_host: None,
            message: String::new(),
            #[cfg(feature = "browser")]
            view: None,
        }),
    );
    h
}

/// Opens `url`. Before the page is ready it is remembered and opened when it is.
pub fn navigate(h: impl Into<HWND>, url: &str) {
    let h: HWND = h.into();
    let Some(b) = (unsafe { win::state::<Browser>(h) }) else { return };
    b.url = url.trim().to_string();
    #[cfg(feature = "browser")]
    if let Some(v) = &b.view {
        v.navigate(&b.url);
    }
}

/// What the page sent last with `window.chrome.webview.postMessage(...)` - a string as it was
/// sent, anything else as JSON. The parent heard [`MESSAGE_RECEIVED`] when it came.
pub fn message(h: impl Into<HWND>) -> String {
    unsafe { win::state::<Browser>(h.into()) }.map(|b| b.message.clone()).unwrap_or_default()
}

/// `text` taken as a message from the page - kept for [`message`], and the parent told - as the
/// page sends one (and as a test sends one in its place: a quiet test cannot click in the page).
pub fn receive(h: impl Into<HWND>, text: &str) {
    let h: HWND = h.into();
    let Some(b) = (unsafe { win::state::<Browser>(h) }) else { return };
    b.message = text.to_string();
    unsafe {
        if let Ok(parent) = wm::GetParent(h) {
            let id = wm::GetDlgCtrlID(h) as usize & 0xFFFF;
            wm::SendMessageW(parent, wm::WM_COMMAND, Some(WPARAM(id | ((MESSAGE_RECEIVED as usize) << 16))), Some(LPARAM(h.0 as isize)));
        }
    }
}

/// Posted to the control from WebView2's handler: a message from the page waits in `pending`.
const WM_MESSAGE: u32 = wm::WM_APP + 0x0B11;

/// The address shown now: the page's own once it has one, else the one asked for.
pub fn url(h: impl Into<HWND>) -> String {
    let h: HWND = h.into();
    let Some(b) = (unsafe { win::state::<Browser>(h) }) else { return String::new() };
    #[cfg(feature = "browser")]
    if let Some(s) = b.view.as_ref().and_then(engine::View::source) {
        return s;
    }
    b.url.clone()
}

/// Loads the page again.
pub fn reload(h: impl Into<HWND>) {
    #[cfg(feature = "browser")]
    if let Some(v) = unsafe { win::state::<Browser>(h.into()) }.and_then(|b| b.view.as_ref()) {
        v.reload();
    }
    #[cfg(not(feature = "browser"))]
    let _ = h.into();
}

/// The page before this one, as the browser's Back button.
pub fn go_back(h: impl Into<HWND>) {
    #[cfg(feature = "browser")]
    if let Some(v) = unsafe { win::state::<Browser>(h.into()) }.and_then(|b| b.view.as_ref()) {
        v.go_back();
    }
    #[cfg(not(feature = "browser"))]
    let _ = h.into();
}

/// Accepts a certificate the computer does not trust - one a server made itself - for `host` only
/// (`192.168.0.10`, `server.office.local`), instead of WebView2's warning page; every other host
/// is checked as any browser checks it. For a program that talks to one server of its own inside
/// an office, whose address it already holds: what this accepts is no weaker than plain HTTP to
/// that server, and the page stays encrypted. Empty takes it back.
pub fn allow_certificate_errors_for(h: impl Into<HWND>, host: &str) {
    if let Some(b) = unsafe { win::state::<Browser>(h.into()) } {
        let host = host.trim().to_ascii_lowercase();
        b.trusted_host = (!host.is_empty()).then_some(host);
    }
}

/// The host of `url`, in lower case, without its port: what [`allow_certificate_errors_for`] is
/// compared with.
pub fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    let host = if authority.starts_with('[') {
        authority.split_once(']').map_or(authority, |(h, _)| h).trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.to_ascii_lowercase()
}

/// Whether a page is showing (WebView2 started).
pub fn ready(h: impl Into<HWND>) -> bool {
    #[cfg(feature = "browser")]
    {
        unsafe { win::state::<Browser>(h.into()) }.is_some_and(|b| b.view.is_some())
    }
    #[cfg(not(feature = "browser"))]
    {
        let _ = h.into();
        false
    }
}

fn start(h: HWND) {
    #[cfg(feature = "browser")]
    {
        // Making WebView2 pumps messages, and the program's own may run in that time - a
        // navigate() among them, which can only remember its address while there is no page. So
        // the state is read again once WebView2 is there, and the page opened is the address asked
        // for last, never the one there was when starting (which left the window blank).
        let made = engine::View::new(h);
        let Some(b) = (unsafe { win::state::<Browser>(h) }) else { return };
        match made {
            Ok(v) => {
                v.navigate(&b.url);
                b.view = Some(v);
                fit(h);
            }
            Err(why) => b.note = why,
        }
    }
    #[cfg(not(feature = "browser"))]
    {
        let Some(b) = (unsafe { win::state::<Browser>(h) }) else { return };
        b.note = t("This program was built without phai-ui's browser feature, so the page cannot be shown.").to_string();
    }
    unsafe {
        let _ = Gdi::InvalidateRect(Some(h), None, true);
    }
}

fn fit(h: HWND) {
    #[cfg(feature = "browser")]
    if let Some(v) = unsafe { win::state::<Browser>(h) }.and_then(|b| b.view.as_ref()) {
        let mut r = RECT::default();
        unsafe {
            let _ = wm::GetClientRect(h, &mut r);
        }
        v.set_bounds(r);
    }
    #[cfg(not(feature = "browser"))]
    let _ = h;
}

extern "system" fn proc_(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_START => {
            start(h);
            LRESULT(0)
        }
        // The page's message, handed on now that WebView2's own handler has returned.
        WM_MESSAGE => {
            let text = unsafe { Box::from_raw(l.0 as *mut String) };
            receive(h, &text);
            LRESULT(0)
        }
        wm::WM_SIZE => {
            fit(h);
            unsafe {
                let _ = Gdi::InvalidateRect(Some(h), None, false);
            }
            LRESULT(0)
        }
        wm::WM_ERASEBKGND => LRESULT(1),
        wm::WM_PAINT => unsafe {
            let mut ps = Gdi::PAINTSTRUCT::default();
            let screen = Gdi::BeginPaint(h, &mut ps);
            let buf = win::off_screen(h, screen);
            let dc = buf.dc;
            let mut r = RECT::default();
            let _ = wm::GetClientRect(h, &mut r);
            win::fill(dc, &r, win::window_background_for(h));
            let note = win::state::<Browser>(h).map(|b| b.note.clone()).unwrap_or_default();
            if !note.is_empty() {
                // A frame, so the control can be seen and placed, and the note in the middle.
                let th = crate::theme::current();
                let line = th.var_color("--border").unwrap_or(crate::theme::Color::rgb(0xc8, 0xc8, 0xc8));
                win::fill(dc, &RECT { left: r.left, top: r.top, right: r.right, bottom: r.top + 1 }, line);
                win::fill(dc, &RECT { left: r.left, top: r.bottom - 1, right: r.right, bottom: r.bottom }, line);
                win::fill(dc, &RECT { left: r.left, top: r.top, right: r.left + 1, bottom: r.bottom }, line);
                win::fill(dc, &RECT { left: r.right - 1, top: r.top, right: r.right, bottom: r.bottom }, line);
                let muted = th.var_color("--muted").unwrap_or(crate::theme::Color::rgb(0x5f, 0x5f, 0x5f));
                let font = win::font(h, 9, false);
                let old = Gdi::SelectObject(dc, font.into());
                Gdi::SetBkMode(dc, Gdi::TRANSPARENT);
                Gdi::SetTextColor(dc, windows::Win32::Foundation::COLORREF(muted.r as u32 | (muted.g as u32) << 8 | (muted.b as u32) << 16));
                let mut text: Vec<u16> = note.encode_utf16().collect();
                let mut box_ = RECT { left: r.left + 12, top: r.top + 12, right: r.right - 12, bottom: r.bottom - 12 };
                let _ = Gdi::DrawTextW(dc, &mut text, &mut box_, Gdi::DT_CENTER | Gdi::DT_VCENTER | Gdi::DT_WORDBREAK | Gdi::DT_NOPREFIX);
                Gdi::SelectObject(dc, old);
            }
            drop(buf);
            let _ = Gdi::EndPaint(h, &ps);
            LRESULT(0)
        },
        wm::WM_NCDESTROY => {
            // Dropping the state closes WebView2 (engine::View's Drop).
            drop(unsafe { win::take_state::<Browser>(h) });
            win::forget_kind(h);
            unsafe { wm::DefWindowProcW(h, msg, w, l) }
        }
        _ => unsafe { wm::DefWindowProcW(h, msg, w, l) },
    }
}

#[cfg(test)]
mod tests {
    use super::host_of;

    #[test]
    fn a_host_is_read_out_of_an_address() {
        assert_eq!(host_of("https://192.168.0.108/phaidesk/admin.php"), "192.168.0.108");
        assert_eq!(host_of("https://Server.Office.Local:8443/x"), "server.office.local");
        assert_eq!(host_of("http://user@host.example/"), "host.example");
        assert_eq!(host_of("https://[::1]:443/"), "::1");
        assert_eq!(host_of("https://evil.example/?h=192.168.0.108"), "evil.example");
        assert_eq!(host_of("https://192.168.0.108.evil.example/"), "192.168.0.108.evil.example");
    }
}

#[cfg(feature = "browser")]
mod engine {
    use std::path::PathBuf;
    use std::sync::mpsc;

    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2_14, COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW,
    };
    use webview2_com::{CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, ServerCertificateErrorDetectedEventHandler, WebMessageReceivedEventHandler};
    use windows::core::{Interface, HRESULT, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{E_POINTER, HWND, RECT};
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_APPLICATION_DIR};

    use crate::text::t;

    pub(super) struct View {
        controller: ICoreWebView2Controller,
        webview: ICoreWebView2,
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// `%LOCALAPPDATA%\<program>\WebView2`: the default, beside the program, is not writable in
    /// Program Files, and WebView2 then fails without a word.
    fn data_folder() -> PathBuf {
        let program = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "PhaiApp".to_string());
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(program).join("WebView2")
    }

    type CreateWithOptions = unsafe extern "system" fn(PCWSTR, PCWSTR, *mut core::ffi::c_void, *mut core::ffi::c_void) -> HRESULT;

    fn environment() -> Result<ICoreWebView2Environment, String> {
        let missing = || t("The page cannot be shown: WebView2Loader.dll is not beside the program.").to_string();
        let name = wide("WebView2Loader.dll");
        let module = unsafe { LoadLibraryExW(PCWSTR(name.as_ptr()), None, LOAD_LIBRARY_SEARCH_APPLICATION_DIR) }.map_err(|_| missing())?;
        let proc = unsafe { GetProcAddress(module, windows::core::s!("CreateCoreWebView2EnvironmentWithOptions")) }.ok_or_else(missing)?;
        // The documented signature of the documented export.
        let create: CreateWithOptions = unsafe { std::mem::transmute(proc) };
        let folder = data_folder();
        let _ = std::fs::create_dir_all(&folder);
        let folder = wide(&folder.to_string_lossy());

        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                let hr = unsafe { create(PCWSTR::null(), PCWSTR(folder.as_ptr()), std::ptr::null_mut(), handler.as_raw()) };
                hr.ok().map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |error, environment| {
                error?;
                let _ = tx.send(environment.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                Ok(())
            }),
        )
        .map_err(|_| no_runtime())?;
        rx.recv().map_err(|_| no_runtime())?.map_err(|_| no_runtime())
    }

    fn no_runtime() -> String {
        t("The page cannot be shown: Microsoft Edge WebView2 Runtime is not installed on this computer.").to_string()
    }

    impl View {
        pub(super) fn new(host: HWND) -> Result<View, String> {
            // WebView2 wants a single-threaded apartment; one the program made already is fine.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let environment = environment()?;
            let (tx, rx) = mpsc::channel();
            CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| unsafe { environment.CreateCoreWebView2Controller(host, &handler).map_err(webview2_com::Error::WindowsError) }),
                Box::new(move |error, controller| {
                    error?;
                    let _ = tx.send(controller.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                    Ok(())
                }),
            )
            .map_err(|_| no_runtime())?;
            let controller = rx.recv().map_err(|_| no_runtime())?.map_err(|_| no_runtime())?;
            let webview = unsafe { controller.CoreWebView2() }.map_err(|_| no_runtime())?;
            unsafe {
                let _ = controller.SetIsVisible(true);
            }
            // A certificate error on the one host the program named is accepted
            // (super::allow_certificate_errors_for); WebView2's own page for every other.
            if let Ok(w14) = webview.cast::<ICoreWebView2_14>() {
                let window = host.0 as isize;
                let mut token = 0i64;
                let handler = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_view, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    let url = unsafe {
                        if args.RequestUri(&mut raw).is_err() || raw.is_null() {
                            return Ok(());
                        }
                        let s = raw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(raw.0 as *const _));
                        s
                    };
                    let trusted = unsafe { crate::win::state::<super::Browser>(HWND(window as *mut _)) }.and_then(|b| b.trusted_host.clone());
                    if trusted.is_some_and(|t| t == super::host_of(&url)) {
                        unsafe {
                            let _ = args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW);
                        }
                    }
                    Ok(())
                }));
                unsafe {
                    let _ = w14.add_ServerCertificateErrorDetected(&handler, &mut token);
                }
            }
            // A message from the page (window.chrome.webview.postMessage): posted to the control,
            // which tells its parent once this handler has returned.
            {
                let window = host.0 as isize;
                let mut token = 0i64;
                let handler = WebMessageReceivedEventHandler::create(Box::new(move |_view, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    let text = unsafe {
                        if args.TryGetWebMessageAsString(&mut raw).is_err() || raw.is_null() {
                            raw = PWSTR::null();
                            if args.WebMessageAsJson(&mut raw).is_err() || raw.is_null() {
                                return Ok(());
                            }
                        }
                        let s = raw.to_string().unwrap_or_default();
                        CoTaskMemFree(Some(raw.0 as *const _));
                        s
                    };
                    let boxed = Box::into_raw(Box::new(text));
                    unsafe {
                        if windows::Win32::UI::WindowsAndMessaging::PostMessageW(Some(HWND(window as *mut _)), super::WM_MESSAGE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(boxed as isize)).is_err() {
                            drop(Box::from_raw(boxed));
                        }
                    }
                    Ok(())
                }));
                unsafe {
                    let _ = webview.add_WebMessageReceived(&handler, &mut token);
                }
            }
            Ok(View { controller, webview })
        }

        pub(super) fn navigate(&self, url: &str) {
            let target = if url.is_empty() { "about:blank" } else { url };
            let w = wide(target);
            unsafe {
                let _ = self.webview.Navigate(PCWSTR(w.as_ptr()));
            }
        }

        pub(super) fn source(&self) -> Option<String> {
            let mut raw = PWSTR::null();
            unsafe {
                self.webview.Source(&mut raw).ok()?;
                if raw.is_null() {
                    return None;
                }
                let s = raw.to_string().ok();
                CoTaskMemFree(Some(raw.0 as *const _));
                s
            }
        }

        pub(super) fn reload(&self) {
            unsafe {
                let _ = self.webview.Reload();
            }
        }

        pub(super) fn go_back(&self) {
            unsafe {
                let _ = self.webview.GoBack();
            }
        }

        pub(super) fn set_bounds(&self, r: RECT) {
            unsafe {
                let _ = self.controller.SetBounds(r);
            }
        }
    }

    impl Drop for View {
        fn drop(&mut self) {
            unsafe {
                let _ = self.controller.Close();
            }
        }
    }

}
