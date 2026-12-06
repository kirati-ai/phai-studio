//! Themes written as CSS: Phai's sheet reader is the crate phai-theme (shared with phai-surface,
//! the forms for Phai OS), all of it given here as before; what only Windows has stays here.

pub use phai_theme::*;

/// Whether Windows is set to dark for apps (Settings > Personalisation > Colours).
pub fn windows_dark() -> bool {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut v: u32 = 1;
    let mut size = 4u32;
    let key = crate::win::wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = crate::win::wide("AppsUseLightTheme");
    let ok = unsafe { RegGetValueW(HKEY_CURRENT_USER, windows::core::PCWSTR(key.as_ptr()), windows::core::PCWSTR(name.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) };
    ok.is_ok() && v == 0
}
