//! A place to save, chosen by looking (browsing), drawn by Studio's windows the same on every system: the
//! owner, 2026-12-12 (เอกสารไผ่'s session): "การบันทึกไฟล์ ใดๆ มันจะต้องมี browse ไปหาตำแหน่งที่จะบันทึก".
//!
//! A program puts [`Folders::rows`] in its save window, and hands every change of the window to
//! [`Folders::changed`]: the places (เอกสาร, เดสก์ท็อป, ดาวน์โหลด, the drives), ขึ้นไป, the folders of the
//! folder shown (a click goes into one), the folder typed (Enter or a change: gone there when it is a folder),
//! สร้างโฟลเดอร์ (a new folder named in the line, gone into). [`Folders::dir`] is where the file goes.
//!
//! What if: a folder that cannot be read (no rights, a drive gone) shows no folders and says so, and stays
//! where it was; a folder of tens of thousands shows the first [`MOST`] (sorted), saying so; hidden folders
//! (a dot first, or hidden on Windows) are not shown; a name with characters no file may have is refused;
//! a folder that is gone when it is chosen is not gone into; a path typed that is not a folder is left for the
//! program (it may be a whole file name).
//!
//! Lifted from phai-os's ไฟล์ (crates/phai-files/src/fsys.rs, the owner pointed at it: "ใน phai-os มี phai
//! exploer อยู่ไหม... เผื่อใช้ได้"): the Thai dictionary's order of names ([`compare_names`]), the person's folders
//! as xdg-user-dirs names them, and the drives of `/proc/mounts` (a USB stick under /media), so the same window
//! is right on Phai OS as on Windows.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::dialog::Dialog;
use crate::dialogparts::{Part, PartKind};

/// The parts' ids.
pub const PLACES: &str = "fold_places";
pub const UP: &str = "fold_up";
pub const PATH: &str = "fold_path";
pub const LIST: &str = "fold_list";
pub const NEW_NAME: &str = "fold_new_name";
pub const NEW: &str = "fold_new";

/// The most folders shown at once.
pub const MOST: usize = 2000;

/// Characters no file or folder name may have on Windows (and so on none of Phai's).
pub const BAD: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// The folder being looked in, its folders and the places to jump to.
#[derive(Debug, Clone)]
pub struct Folders {
    /// The folder shown: where the file goes.
    pub dir: PathBuf,
    /// Its folders (sorted, at most [`MOST`]).
    pub subs: Vec<PathBuf>,
    /// Places: (words, folder).
    pub places: Vec<(String, PathBuf)>,
    /// A word on what happened (cannot be read, cut to MOST, a name refused); empty: nothing.
    pub note: String,
}

impl Folders {
    /// Looking in `dir` (the nearest folder above it that is there; the home folder when none is).
    pub fn new(dir: &Path) -> Folders {
        let places = places();
        let mut f = Folders { dir: PathBuf::new(), subs: Vec::new(), places, note: String::new() };
        let start = dir.ancestors().find(|a| !a.as_os_str().is_empty() && a.is_dir()).map(Path::to_path_buf).or_else(home).unwrap_or_else(std::env::temp_dir);
        f.go(&start);
        f
    }

    /// Into `dir`: false (and stays) when it is not a folder.
    pub fn go(&mut self, dir: &Path) -> bool {
        if !dir.is_dir() {
            self.note = format!("ไม่พบโฟลเดอร์ «{}»", dir.display());
            return false;
        }
        self.dir = dir.to_path_buf();
        let (subs, note) = list(dir);
        self.subs = subs;
        self.note = note;
        true
    }

    /// One folder up: false at the top.
    pub fn up(&mut self) -> bool {
        match self.dir.parent().map(Path::to_path_buf) {
            Some(p) if !p.as_os_str().is_empty() => self.go(&p),
            _ => false,
        }
    }

    /// A new folder `name` in the one shown, gone into: false (saying why) when it cannot be.
    pub fn make(&mut self, name: &str) -> bool {
        let name = name.trim().trim_end_matches('.');
        if name.is_empty() || name.contains(BAD) || name.chars().any(char::is_control) || name == ".." {
            self.note = "ชื่อโฟลเดอร์ใช้ไม่ได้ (ห้าม < > : \" / \\ | ? *)".into();
            return false;
        }
        let p = self.dir.join(name);
        if !p.is_dir() {
            if let Err(e) = std::fs::create_dir(&p) {
                self.note = format!("สร้างโฟลเดอร์ไม่ได้: {e}");
                return false;
            }
        }
        self.go(&p)
    }

    /// The window's rows: places and ขึ้นไป; the folder; its folders; a new folder.
    pub fn rows(&self) -> Vec<Vec<Part>> {
        let names: Vec<&str> = self.places.iter().map(|p| p.0.as_str()).collect();
        let at = self.places.iter().position(|p| p.1 == self.dir);
        let items = self.items();
        vec![
            vec![Part::choice(PLACES, "ไปที่", &names, at).weight(3), Part::button(UP, "ขึ้นไปหนึ่งระดับ")],
            vec![Part::text(PATH, "โฟลเดอร์", &self.dir.display().to_string())],
            vec![Part::list(LIST, &self.list_label(), items, None, 6, false)],
            vec![Part::text(NEW_NAME, "โฟลเดอร์ใหม่", "").weight(3), Part::button(NEW, "สร้างโฟลเดอร์")],
        ]
    }

    fn items(&self) -> Vec<String> {
        self.subs.iter().map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())).collect()
    }

    fn list_label(&self) -> String {
        if self.note.is_empty() {
            "โฟลเดอร์ในนี้ (คลิกเพื่อเข้าไป)".into()
        } else {
            format!("โฟลเดอร์ในนี้: {}", self.note)
        }
    }

    /// A part of `d` changed (or was pressed): true when it was one of these, the window shown again.
    pub fn changed(&mut self, d: &mut Dialog, id: &str) -> bool {
        match id {
            PLACES => {
                if let Some(p) = d.chosen(PLACES).and_then(|i| self.places.get(i)).map(|p| p.1.clone()) {
                    self.go(&p);
                }
            }
            UP => {
                self.up();
            }
            LIST => {
                if let Some(p) = d.chosen(LIST).and_then(|i| self.subs.get(i)).cloned() {
                    self.go(&p);
                }
            }
            PATH => {
                // only a folder typed whole is gone to; anything else waits (it may be a file's name)
                let typed = PathBuf::from(d.text_of(PATH).unwrap_or_default().trim());
                if typed.is_dir() && typed != self.dir {
                    self.go(&typed);
                } else {
                    return true;
                }
            }
            NEW => {
                let name = d.text_of(NEW_NAME).unwrap_or_default();
                if self.make(&name) {
                    if let Some(PartKind::Text(e)) = d.part_mut(NEW_NAME).map(|p| &mut p.kind) {
                        *e = crate::Edit::new("");
                    }
                }
            }
            _ => return false,
        }
        self.show(d);
        true
    }

    /// The window's parts set to the folder shown.
    pub fn show(&self, d: &mut Dialog) {
        let at = self.places.iter().position(|p| p.1 == self.dir);
        if let Some(PartKind::Choice(c)) = d.part_mut(PLACES).map(|p| &mut p.kind) {
            c.chosen = at;
        }
        if let Some(PartKind::Text(e)) = d.part_mut(PATH).map(|p| &mut p.kind) {
            *e = crate::Edit::new(self.dir.display().to_string());
        }
        let items = self.items();
        let label = self.list_label();
        if let Some(p) = d.part_mut(LIST) {
            p.label = label;
            if let PartKind::List(l) = &mut p.kind {
                l.combo.items = items;
                l.combo.chosen = None;
                l.combo.top = 0;
                l.typed = crate::Edit::new("");
            }
        }
    }

    /// Where the file goes: the folder typed when it is one, else the folder shown.
    pub fn chosen(&self, d: &Dialog) -> PathBuf {
        let typed = PathBuf::from(d.text_of(PATH).unwrap_or_default().trim());
        if typed.is_dir() { typed } else { self.dir.clone() }
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).filter(|h| h.is_dir())
}

/// The places to jump to: the home's folders, then the drives (Windows) or the top (`/`).
pub fn places() -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut add = |w: String, p: PathBuf| {
        if p.is_dir() && !out.iter().any(|(_, q)| *q == p) {
            out.push((w, p));
        }
    };
    if let Some(h) = home() {
        // xdg-user-dirs' names first (Phai OS, Linux), then Phai's Thai names, then Windows' English ones
        let dirs = std::fs::read_to_string(h.join(".config/user-dirs.dirs")).unwrap_or_default();
        let named = |key: &str| -> Option<PathBuf> {
            let line = dirs.lines().find(|l| l.trim_start().starts_with(key))?;
            let v = line.split_once('=')?.1.trim().trim_matches('"');
            let p = if let Some(rest) = v.strip_prefix("$HOME") { h.join(rest.trim_start_matches('/')) } else { PathBuf::from(v) };
            (p != h).then_some(p)
        };
        for (key, w, en) in [("XDG_DOCUMENTS_DIR", "เอกสาร", "Documents"), ("XDG_DESKTOP_DIR", "เดสก์ท็อป", "Desktop"), ("XDG_DOWNLOAD_DIR", "ดาวน์โหลด", "Downloads"), ("XDG_PICTURES_DIR", "รูปภาพ", "Pictures")] {
            if let Some(p) = named(key).into_iter().chain([h.join(w), h.join(en)]).find(|p| p.is_dir()) {
                add(w.into(), p);
            }
        }
        let name = h.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        add(format!("โฟลเดอร์ส่วนตัว ({name})"), h);
    }
    if cfg!(windows) {
        // C: to Z: (A: and B: were floppy drives: asking them can wait for a disk)
        for c in b'C'..=b'Z' {
            let p = PathBuf::from(format!("{}:\\", c as char));
            add(format!("ไดรฟ์ {}:", c as char), p);
        }
    } else {
        // the system's disk and each stick or disk mounted under /media, /run/media, /mnt
        let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
        let mut ds = drives(&mounts);
        if ds.is_empty() {
            ds.push(("ดิสก์ระบบ".into(), PathBuf::from("/")));
        }
        for (w, p) in ds {
            add(w, p);
        }
    }
    out
}

/// The drives in `/proc/mounts`' words: the system's own (`/`) and every mount under /media,
/// /run/media and /mnt (spaces in a mount point are written `\040` there).
pub fn drives(mounts: &str) -> Vec<(String, PathBuf)> {
    let unescape = |s: &str| {
        let mut out = String::new();
        let b = s.as_bytes();
        let mut i = 0;
        let mut bytes = Vec::new();
        while i < b.len() {
            if b[i] == b'\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c)) {
                bytes.push(u8::from_str_radix(&s[i + 1..i + 4], 8).unwrap_or(b'?'));
                i += 4;
            } else {
                bytes.push(b[i]);
                i += 1;
            }
        }
        out.push_str(&String::from_utf8_lossy(&bytes));
        out
    };
    let mut out = Vec::new();
    for line in mounts.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 3 {
            continue;
        }
        let (dev, at) = (f[0], unescape(f[1]));
        if at == "/" {
            out.insert(0, ("ดิสก์ระบบ".to_string(), PathBuf::from("/")));
        } else if ["/media/", "/run/media/", "/mnt/"].iter().any(|p| at.starts_with(p)) && dev.starts_with("/dev/") {
            let words = Path::new(&at).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| at.clone());
            out.push((words, PathBuf::from(at)));
        }
    }
    out
}

/// A name's key for a Thai dictionary's order: a vowel written before its consonant (เ แ โ ใ ไ)
/// is read after it (เก sorts with ก), letters of either case together, digits as numbers.
fn thai_key(s: &str) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if ('\u{0E40}'..='\u{0E44}').contains(&c) && i + 1 < chars.len() && ('\u{0E01}'..='\u{0E2E}').contains(&chars[i + 1]) {
            out.push(chars[i + 1]);
            out.push(c);
            i += 2;
            continue;
        }
        out.extend(c.to_lowercase());
        i += 1;
    }
    out
}

/// Two names in the order people expect: Thai as a dictionary has it, letters of any case together,
/// and runs of digits by their value (ไฟล์ 2 before ไฟล์ 10, as Explorer does).
pub fn compare_names(a: &str, b: &str) -> Ordering {
    let (ka, kb) = (thai_key(a), thai_key(b));
    let (mut i, mut j) = (0, 0);
    while i < ka.len() && j < kb.len() {
        let (ca, cb) = (ka[i], kb[j]);
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let (si, sj) = (i, j);
            while i < ka.len() && ka[i].is_ascii_digit() {
                i += 1;
            }
            while j < kb.len() && kb[j].is_ascii_digit() {
                j += 1;
            }
            // by value: fewer digits after leading zeros is smaller; then digit by digit
            let na: String = ka[si..i].iter().collect::<String>().trim_start_matches('0').to_string();
            let nb: String = kb[sj..j].iter().collect::<String>().trim_start_matches('0').to_string();
            let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
            if o != Ordering::Equal {
                return o;
            }
            continue;
        }
        if ca != cb {
            return ca.cmp(&cb);
        }
        i += 1;
        j += 1;
    }
    (ka.len() - i).cmp(&(kb.len() - j)).then_with(|| a.cmp(b))
}


/// A folder's folders, in the Thai dictionary's order ([`compare_names`]), hidden ones left out, at most [`MOST`]; and a word
/// when it could not be read or was cut.
pub fn list(dir: &Path) -> (Vec<PathBuf>, String) {
    let Ok(rd) = std::fs::read_dir(dir) else { return (Vec::new(), "อ่านโฟลเดอร์นี้ไม่ได้".into()) };
    let mut subs: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter(|e| !hidden(e))
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    subs.sort_by(|a, b| compare_names(&a.0, &b.0));
    let note = if subs.len() > MOST { format!("แสดง {MOST} โฟลเดอร์แรกจาก {}", subs.len()) } else { String::new() };
    subs.truncate(MOST);
    (subs.into_iter().map(|s| s.1).collect(), note)
}

fn hidden(e: &std::fs::DirEntry) -> bool {
    if e.file_name().to_string_lossy().starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_HIDDEN 2, FILE_ATTRIBUTE_SYSTEM 4
        if e.metadata().is_ok_and(|m| m.file_attributes() & 6 != 0) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogparts::Page;

    fn window(f: &Folders) -> Dialog {
        let mut page = Page::new("บันทึก");
        for r in f.rows() {
            page = page.row(r);
        }
        Dialog::with_pages("บันทึก", vec![page], 560, "ยกเลิก", "บันทึก")
    }

    /// Looking: into a folder by a click, up, to a place, to a folder typed; a new folder made and gone into;
    /// hidden folders and files not shown; a folder gone or a bad name refused, staying where it was.
    #[test]
    fn a_save_place_is_found_by_looking() {
        let root = std::env::temp_dir().join(format!("phai-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["ข", "a", "B", ".ซ่อน"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("file.txt"), "x").unwrap();
        let mut f = Folders::new(&root.join("ไม่มี").join("ลึก"));
        assert_eq!(f.dir, root, "the nearest folder that is there");
        let mut d = window(&f);
        let names = |d: &Dialog| match &d.pages[0].rows[2][0].kind {
            PartKind::List(l) => l.combo.items.clone(),
            _ => vec![],
        };
        assert_eq!(names(&d), ["a", "B", "ข"], "in order, no hidden folder, no file");
        // a click into B
        if let Some(PartKind::List(l)) = d.part_mut(LIST).map(|p| &mut p.kind) {
            l.combo.chosen = Some(1);
        }
        assert!(f.changed(&mut d, LIST));
        assert_eq!(f.dir, root.join("B"));
        assert_eq!(d.text_of(PATH).map(PathBuf::from), Some(root.join("B")));
        assert!(names(&d).is_empty());
        // a new folder, gone into; a bad name refused
        if let Some(PartKind::Text(e)) = d.part_mut(NEW_NAME).map(|p| &mut p.kind) {
            *e = crate::Edit::new("งาน?");
        }
        f.changed(&mut d, NEW);
        assert_eq!(f.dir, root.join("B"));
        assert!(f.note.contains("ใช้ไม่ได้"));
        if let Some(PartKind::Text(e)) = d.part_mut(NEW_NAME).map(|p| &mut p.kind) {
            *e = crate::Edit::new(" งาน 2569 ");
        }
        f.changed(&mut d, NEW);
        assert_eq!(f.dir, root.join("B").join("งาน 2569"));
        assert!(f.dir.is_dir());
        assert_eq!(d.text_of(NEW_NAME).as_deref(), Some(""));
        // up twice
        f.changed(&mut d, UP);
        f.changed(&mut d, UP);
        assert_eq!(f.dir, root);
        // a folder typed
        if let Some(PartKind::Text(e)) = d.part_mut(PATH).map(|p| &mut p.kind) {
            *e = crate::Edit::new(root.join("ข").display().to_string());
        }
        f.changed(&mut d, PATH);
        assert_eq!(f.dir, root.join("ข"));
        // a file name typed: waits, and is not where it goes
        if let Some(PartKind::Text(e)) = d.part_mut(PATH).map(|p| &mut p.kind) {
            *e = crate::Edit::new(root.join("file.txt").display().to_string());
        }
        f.changed(&mut d, PATH);
        assert_eq!((f.dir.clone(), f.chosen(&d)), (root.join("ข"), root.join("ข")));
        // a folder gone before it is clicked
        f.go(&root);
        f.show(&mut d);
        std::fs::remove_dir(root.join("a")).unwrap();
        if let Some(PartKind::List(l)) = d.part_mut(LIST).map(|p| &mut p.kind) {
            l.combo.chosen = Some(0);
        }
        f.changed(&mut d, LIST);
        assert_eq!(f.dir, root, "stays");
        assert!(f.note.contains("ไม่พบ"));
        // another window's part is not theirs
        assert!(!f.changed(&mut d, "font_size"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The order and the drives lifted from ไฟล์: เก with ก, digits by value, any case together; a stick under
    /// /media (a space written \\040) and the system's disk, nothing else of /proc/mounts.
    #[test]
    fn names_sort_as_a_thai_dictionary_and_sticks_are_drives() {
        let mut v = vec!["ไฟล์ 10", "ขวด", "เก่า", "ไฟล์ 2", "b", "A", "กา"];
        v.sort_by(|a, b| compare_names(a, b));
        assert_eq!(v, ["A", "b", "กา", "เก่า", "ขวด", "ไฟล์ 2", "ไฟล์ 10"]);
        let m = "/dev/sda2 / ext4 rw 0 0\nproc /proc proc rw 0 0\n/dev/sdb1 /media/ผม/USB\\040Stick vfat rw 0 0\ntmpfs /media/x tmpfs rw 0 0\n";
        assert_eq!(drives(m), [("ดิสก์ระบบ".to_string(), PathBuf::from("/")), ("USB Stick".to_string(), PathBuf::from("/media/ผม/USB Stick"))]);
    }

    /// Places: each once, each a folder; a folder that cannot be read says so.
    #[test]
    fn the_places_are_folders_each_once() {
        let p = places();
        assert!(!p.is_empty());
        for (i, (_, d)) in p.iter().enumerate() {
            assert!(d.is_dir());
            assert!(!p[..i].iter().any(|(_, e)| e == d));
        }
        let (subs, note) = list(Path::new("ไม่มีที่นี่แน่นอน"));
        assert!(subs.is_empty() && !note.is_empty());
    }
}
