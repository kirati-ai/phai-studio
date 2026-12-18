//! The one licence of every Phai program: ใบอนุญาตไผ่ 1.1 · Phai License 1.1.
//!
//! Every Phai program's About reads the licence from here, not from words of its own: it shows [`NAME`]
//! and [`COPYRIGHT`], and a link or button "ใบอนุญาต · Licence" calls [`open`], which shows [`TEXT`] in
//! the system's text viewer. [`TEXT`] is the one text, `LICENSES/Phai-License-1.1.md` in Phai Studio's
//! repository, taken in when the program is built: it changes there and nowhere else.
//!
//! ไทย: ใบอนุญาตฉบับเดียวของทุกโปรแกรมไผ่ หน้า About ของทุกโปรแกรมอ่านจากที่นี่ แสดง NAME และ COPYRIGHT
//! และปุ่ม "ใบอนุญาต · Licence" เรียก open() เปิดข้อความเต็ม
//!
//! What if: the temporary folder cannot be written (read-only, full): the text is opened from nowhere and
//! [`open`] answers `false`, the program going on; two programs open it at once: each writes the same bytes;
//! the file is open in a viewer while written again: the write fails, the file there already says the same.

use std::path::PathBuf;

/// The whole licence, Thai first then English, as the one file holds it: the crate's own LICENSE, a copy
/// of LICENSES/Phai-License-1.1.md that the garden check keeps the same. Not the file above the crate: phai-ui
/// is installed beside Phai Studio alone (its setup packs crates, not the repository), where
/// `../../../LICENSES` is outside it and a project built with the installed Studio did not compile.
pub const TEXT: &str = include_str!("../LICENSE");

/// The licence's name, Thai first.
pub const NAME: &str = "ใบอนุญาตไผ่ 1.1 · Phai License 1.1";

/// The owner's signature, which every Phai program carries.
pub const COPYRIGHT: &str = "Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)";

/// The words of a link or button that opens the licence (one short line).
pub const LINK: &str = "ใบอนุญาต · Licence";

/// The licence written as a text file in the temporary folder (`Phai-License-1.1.txt`), for a viewer to
/// show; `None` when it cannot be written and no copy of it is there.
pub fn file() -> Option<PathBuf> {
    let path = std::env::temp_dir().join("Phai-License-1.1.txt");
    // A BOM, so that Notepad and every viewer read the Thai as UTF-8.
    let mut bytes = Vec::with_capacity(TEXT.len() + 3);
    bytes.extend_from_slice(b"\xEF\xBB\xBF");
    bytes.extend_from_slice(TEXT.as_bytes());
    if std::fs::read(&path).ok().as_deref() == Some(&bytes[..]) {
        return Some(path);
    }
    match std::fs::write(&path, &bytes) {
        Ok(()) => Some(path),
        Err(_) => None,
    }
}

/// Shows the whole licence in the system's text viewer; `false` when it could not be written.
pub fn open() -> bool {
    let Some(path) = file() else { return false };
    let target = path.to_string_lossy().to_string();
    #[cfg(windows)]
    crate::app::open_with_windows(&target);
    #[cfg(not(windows))]
    let _ = std::process::Command::new("xdg-open").arg(&target).spawn();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_the_one_file() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSES/Phai-License-1.1.md");
        let file = std::fs::read_to_string(path).unwrap();
        assert_eq!(TEXT, file);
        assert!(TEXT.starts_with(NAME), "the text begins with its name");
        assert!(TEXT.contains(COPYRIGHT), "the text carries the signature");
    }

    #[test]
    fn the_file_holds_the_text() {
        let p = file().expect("the temporary folder takes it");
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[3..], TEXT.as_bytes());
        // written again: the same
        assert_eq!(file(), Some(p));
    }
}
