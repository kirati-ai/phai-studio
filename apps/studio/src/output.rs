//! Output: what builds, runs, tests, data and tools write, one line after another - Visual Studio's Output
//! window. A form of Studio's own (output.phf), the same on Windows and Linux: in the IDE the bottom panel holds
//! it (`OutputUi::create_in`), on Linux `phai-studio --output [FILE]` opens it alone (docs/studio-on-linux.md).
//!
//! The lines are kept here ([`Lines`]), shared by the form and whoever writes to it (the bottom panel); what is
//! new reaches the box in one piece a few times a second, so a build's 100,000 lines cost what they are, not
//! what all the lines before each of them are. A line names a file and a line in it (`src/main.rs:4:13`): a
//! double-click there, or Go to, opens it.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::output_ui::{OutputEvents, OutputUi};
use phai_ui::text::{t, tf};

/// Output's sources, in "Show output from"'s order after All.
pub const OUT_BUILD: usize = 1;
pub const OUT_DEBUG: usize = 2;
pub const OUT_TESTS: usize = 3;
pub const OUT_DATA: usize = 4;
/// External Tools' output, and an added language server that would not start.
pub const OUT_TOOLS: usize = 5;
/// Lines Output keeps; the oldest go first.
pub const OUT_KEEP: usize = 20_000;
/// The longest line kept, in letters: a longer one is cut there and ends in `…` (a minified file printed whole,
/// a megabyte of JSON on one line), so the box draws it and the memory kept stays bounded.
pub const LINE_MOST: usize = 4_000;

/// Some lines as a build writes them, for a test and a picture: a file's line among them, Thai, a path with
/// spaces, a line with no file, a very long line, then `n` numbered lines.
pub fn sample_lines(n: usize) -> Vec<(usize, String)> {
    let mut v = vec![
        (OUT_BUILD, r"   Compiling demo v0.1.0 (D:\งาน ไผ่\demo)".to_string()),
        (OUT_BUILD, "error[E0425]: cannot find value `total` in this scope".to_string()),
        (OUT_BUILD, r"  --> src\main.rs:4:13".to_string()),
        (OUT_BUILD, "warning: ตัวแปร `ราคา` ไม่ได้ใช้".to_string()),
        (OUT_BUILD, r"  --> D:\งาน ไผ่\demo\src\ร้าน.rs:12:9".to_string()),
        (OUT_DEBUG, "thread 'main' panicked at src/main.rs:9:5:".to_string()),
        (OUT_BUILD, format!("{} (the end of a very long line)", "ไผ่ bamboo ".repeat(600))),
    ];
    v.extend((1..=n).map(|k| (OUT_BUILD, format!("line {k} of {n}"))));
    v
}

/// A place a line names: a file (as the line writes it), its line and its column (from 1; 1 when the line
/// says none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

/// The places `line` may name, the likeliest first: `path:line[:column]` (Rust, gcc, Python's own), and
/// `path(line[,column])` (MSVC, C#). A path may hold spaces or Thai, so each place comes as several readings
/// of where its path starts - the word before the number, then with the words before it - for the caller to
/// take the first that is a file ([`find`]). A drive's colon (`C:\`) is not a line's.
pub fn places(line: &str) -> Vec<Place> {
    let line = line.trim_end_matches(['\r', '\n']);
    let mut out: Vec<Place> = Vec::new();
    let b = line.as_bytes();
    let digits = |from: usize| -> usize { b[from..].iter().take_while(|c| c.is_ascii_digit()).count() };
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        // `path:12` or `path:12:5`, `path(12)` or `path(12,5)`
        let (num_at, close) = match c {
            b':' => (i + 1, None),
            b'(' => (i + 1, Some(b')')),
            _ => {
                i += 1;
                continue;
            }
        };
        let n = digits(num_at);
        // a drive's colon: one letter before it at the start of a word, and no number after
        if n == 0 || i == 0 {
            i += 1;
            continue;
        }
        let Ok(ln) = line[num_at..num_at + n].parse::<u32>() else {
            i += 1;
            continue;
        };
        let mut col = 1;
        let mut end = num_at + n;
        if end + 1 < b.len() && (b[end] == b':' || b[end] == b',') && b[end + 1].is_ascii_digit() {
            let m = digits(end + 1);
            col = line[end + 1..end + 1 + m].parse().unwrap_or(1);
            end += 1 + m;
        }
        if let Some(cl) = close {
            if b.get(end) != Some(&cl) {
                i += 1;
                continue;
            }
        }
        // where the path may start: after a space or a quote or a bracket, nearest first, then the line's start
        let head = &line[..i];
        let mut starts: Vec<usize> = head.char_indices().filter(|(_, ch)| matches!(ch, ' ' | '\t' | '"' | '\'' | '<' | '(' | '[' | '`' | '=')).map(|(k, ch)| k + ch.len_utf8()).collect();
        starts.reverse();
        starts.push(0);
        for s in starts {
            let file = head[s..].trim_start_matches("file:///").trim();
            // rustc's arrow before a path is not part of it
            if file.starts_with("--> ") {
                continue;
            }
            // a path has a name with a dot or a slash (not "error" in "error:12", not "line" in "line 3:4")
            if file.is_empty() || !(file.contains(['/', '\\']) || file.rsplit_once('.').is_some_and(|(a, e)| !a.is_empty() && !e.is_empty() && e.chars().all(|c| c.is_alphanumeric()))) {
                continue;
            }
            let p = Place { file: file.to_string(), line: ln.max(1), column: col.max(1) };
            if !out.contains(&p) {
                out.push(p);
            }
        }
        i = end;
    }
    out
}

/// The path `line` names as it writes it, for words that say it is not there: the whole of one that reads as a
/// whole path (`D:\งาน ไผ่\a.rs`, `/home/a.rs`), else the nearest reading.
pub fn named(line: &str) -> String {
    let p = places(line);
    let whole = |f: &str| {
        let b = f.as_bytes();
        f.starts_with(['/', '\\']) || (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/'))
    };
    p.iter().find(|x| whole(&x.file)).or(p.first()).map(|x| x.file.clone()).unwrap_or_default()
}

/// The first of `line`'s places that is a file, as it is or from one of `bases` (the project's folder, the
/// workspace's): the file's whole path, its line and its column. None when the line names no file there.
pub fn find(line: &str, bases: &[PathBuf]) -> Option<(PathBuf, u32, u32)> {
    for p in places(line) {
        let named = Path::new(&p.file);
        let mut tries = vec![named.to_path_buf()];
        if named.is_relative() {
            tries.extend(bases.iter().map(|b| b.join(named)));
        }
        if let Some(f) = tries.into_iter().find(|f| f.is_file()) {
            return Some((f, p.line, p.column));
        }
    }
    None
}

/// The line of `text` that UTF-16 place `at` (a text box's caret) falls in, its new line not included -
/// `\r\n` or `\n`, as Windows' and Linux's boxes hold them.
pub fn line_at(text: &str, at: usize) -> &str {
    let mut n = 0;
    let mut byte = text.len();
    for (i, c) in text.char_indices() {
        if n >= at {
            byte = i;
            break;
        }
        n += c.len_utf16();
    }
    let start = text[..byte].rfind('\n').map(|k| k + 1).unwrap_or(0);
    let end = text[byte..].find('\n').map(|k| byte + k).unwrap_or(text.len());
    text[start..end].trim_end_matches('\r')
}

/// A line as it is kept: no new lines inside it, at most [`LINE_MOST`] letters.
pub fn kept(line: &str) -> String {
    let line = line.trim_end_matches(['\r', '\n']);
    let one: String = if line.contains(['\r', '\n']) { line.replace("\r\n", " ").replace(['\r', '\n'], " ") } else { line.to_string() };
    match one.char_indices().nth(LINE_MOST) {
        Some((cut, _)) => format!("{}…", &one[..cut]),
        None => one,
    }
}

/// What the box is to do next, asked by the form's timer ([`Lines::take`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Nothing new.
    None,
    /// These words at the end.
    Add(String),
    /// All its words again (a source chosen, the box emptied, the oldest lines let go).
    All(String),
}

/// Output's lines, each with its source; what the box has not shown yet; the source shown (0: all).
#[derive(Default)]
pub struct Lines {
    lines: VecDeque<(usize, String)>,
    /// Words for the end of the box, and how many lines they are.
    pending: String,
    pending_lines: usize,
    /// The box is to be filled again rather than added to.
    refill: bool,
    /// Lines the box holds now (of the source shown).
    in_box: usize,
    shown: usize,
    /// The source chosen in the form's drop-down changed by the lines themselves (a line of another
    /// source while one is shown): the drop-down to follow.
    turned: Option<usize>,
}

/// The lines shared by the form and its writers.
pub type Shared = Rc<RefCell<Lines>>;

impl Lines {
    pub fn shared() -> Shared {
        Rc::new(RefCell::new(Lines::default()))
    }

    /// One more line from `source`. Output showing another source's turns to this one, as Visual Studio's does.
    pub fn add(&mut self, source: usize, line: &str) {
        let line = kept(line);
        self.lines.push_back((source, line));
        if self.lines.len() > OUT_KEEP {
            self.lines.pop_front();
        }
        if self.shown != 0 && self.shown != source {
            self.shown = source;
            self.turned = Some(source);
            self.refill = true;
        }
        if self.refill {
            return;
        }
        // the box past half as many again as are kept: filled again from the lines kept (once in so many lines,
        // so each line costs the same however many came before); words waiting past that are dropped the same way
        if self.in_box + self.pending_lines + 1 > OUT_KEEP + OUT_KEEP / 2 {
            self.refill = true;
            self.pending.clear();
            self.pending_lines = 0;
            return;
        }
        let (_, l) = self.lines.back().expect("just added");
        self.pending.push_str(l);
        self.pending.push_str(NL);
        self.pending_lines += 1;
    }

    /// The lines of `source` gone (a new build: the build's lines before it), the rest kept.
    pub fn clear_source(&mut self, source: usize) {
        self.lines.retain(|(s, _)| *s != source);
        self.refill = true;
    }

    /// Every line gone (Clear All).
    pub fn clear(&mut self) {
        self.lines.clear();
        self.refill = true;
    }

    /// The source shown (0: all), as the drop-down chose it.
    pub fn show(&mut self, source: usize) {
        if source != self.shown {
            self.shown = source;
            self.refill = true;
        }
    }

    pub fn shown(&self) -> usize {
        self.shown
    }

    /// The source the lines turned the drop-down to, once.
    pub fn turned(&mut self) -> Option<usize> {
        self.turned.take()
    }

    /// The last `n` lines `source` wrote, oldest first.
    pub fn last(&self, source: usize, n: usize) -> Vec<String> {
        let mut v: Vec<String> = self.lines.iter().rev().filter(|(s, _)| *s == source).take(n).map(|(_, l)| l.clone()).collect();
        v.reverse();
        v
    }

    /// Every line of the source shown, as the box holds them.
    pub fn text(&self) -> String {
        let mut s = String::new();
        for (_, l) in self.lines.iter().filter(|(s, _)| self.shown == 0 || *s == self.shown) {
            s.push_str(l);
            s.push_str(NL);
        }
        s
    }

    /// What the box is to do now; after it, the box is as the lines are.
    pub fn take(&mut self) -> Change {
        if self.refill {
            self.refill = false;
            self.pending.clear();
            self.pending_lines = 0;
            self.in_box = self.lines.iter().filter(|(s, _)| self.shown == 0 || *s == self.shown).count();
            return Change::All(self.text());
        }
        if self.pending.is_empty() {
            return Change::None;
        }
        self.in_box += self.pending_lines;
        self.pending_lines = 0;
        Change::Add(std::mem::take(&mut self.pending))
    }
}

/// The form's code: the lines shared with whoever writes them; what opens a file at a line (the IDE's editor;
/// none: the place is said, as Linux's Output alone has no editor yet); the folders a relative path is read from.
/// Lines still to come (`feed`: a file read, a test's) reach it a few thousand a tick, as a build's do.
#[derive(Default)]
pub struct Output {
    pub lines: Shared,
    pub open: Option<fn(&Path, u32, u32)>,
    pub bases: Option<fn() -> Vec<PathBuf>>,
    pub feed: VecDeque<(usize, String)>,
}

/// Lines of [`Output::feed`] taken each tick.
const FEED_TICK: usize = 5_000;

impl Output {
    pub fn new(lines: Shared) -> Output {
        Output { lines, ..Output::default() }
    }

    /// The box as the lines are: what is new added at its end, or all of it again; the drop-down turned when a
    /// line of another source came.
    fn flush(&mut self, ui: &OutputUi) {
        let (turned, change) = {
            let mut l = self.lines.borrow_mut();
            (l.turned(), l.take())
        };
        if let Some(k) = turned {
            ui.source.set_selected_index(Some(k));
        }
        match change {
            Change::None => {}
            Change::Add(s) => ui.text.append_text(&s),
            Change::All(s) => {
                ui.text.set_text(&s);
                // the newest line in sight
                let end = s.encode_utf16().count();
                ui.text.select(end, 0);
                ui.text.scroll_to_caret();
            }
        }
    }

    /// `PHAI_OUTPUT_GO=K` (a test, a picture): once the box has line K (from 0), it is opened - on Windows by a
    /// double-click sent to its first letter as the mouse sends it, on Linux by the caret put there and Go to's
    /// method run (a text box's double-click there is phai-ui's test).
    fn test_go(&mut self, ui: &OutputUi) {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let Some(k) = std::env::var("PHAI_OUTPUT_GO").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
        if !self.feed.is_empty() || DONE.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let text = ui.text.text();
        if text.split('\n').count() <= k + 1 {
            return;
        }
        let start: usize = text.split_inclusive('\n').take(k).map(|l| l.encode_utf16().count()).sum();
        DONE.store(true, std::sync::atomic::Ordering::Relaxed);
        // the line in view first, as a person scrolls to it
        ui.text.select(start, 0);
        ui.text.scroll_to_caret();
        #[cfg(windows)]
        unsafe {
            use windows::Win32::Foundation::{LPARAM, WPARAM};
            use windows::Win32::UI::WindowsAndMessaging as wm;
            let h = ui.text.hwnd();
            // the first letter's place in the box (EM_POSFROMCHAR), two pixels in
            let at = wm::SendMessageW(h, 0x00D6, Some(WPARAM(start)), None).0 as u32;
            let (x, y) = ((at & 0xFFFF) as isize + 2, ((at >> 16) & 0xFFFF) as isize + 2);
            let l = LPARAM((y << 16) | (x & 0xFFFF));
            for m in [wm::WM_LBUTTONDOWN, wm::WM_LBUTTONUP, wm::WM_LBUTTONDBLCLK, wm::WM_LBUTTONUP] {
                wm::SendMessageW(h, m, Some(WPARAM(if m == wm::WM_LBUTTONUP { 0 } else { 1 })), Some(l));
            }
        }
        // (Go to's own method, as a click on it runs it: a click sent from inside this method would wait for it)
        #[cfg(not(windows))]
        self.go(ui);
    }

    /// The file and line the box's line at the caret names, opened (or said); a line that names none, said.
    fn go(&mut self, ui: &OutputUi) {
        let text = ui.text.text();
        let line = line_at(&text, ui.text.selection_start()).to_string();
        let bases = self.bases.map(|b| b()).unwrap_or_else(|| std::env::current_dir().into_iter().collect());
        match (find(&line, &bases), self.open) {
            (Some((f, l, c)), Some(open)) => open(&f, l, c),
            (Some((f, l, c)), None) => ui.alert(&tf("{0}, line {1}, column {2}", &[&f.display(), &l, &c])),
            (None, _) if !places(&line).is_empty() => ui.alert(&tf("{0} is not a file here", &[&named(&line)])),
            (None, _) => ui.alert(t("This line names no file")),
        }
    }
}

impl OutputEvents for Output {
    fn loaded(&mut self, ui: &OutputUi) {
        ui.source.set_selected_index(Some(self.lines.borrow().shown()));
        self.lines.borrow_mut().refill = true;
        self.flush(ui);
    }

    fn source_changed(&mut self, ui: &OutputUi) {
        let k = ui.source.selected_index().unwrap_or(0);
        self.lines.borrow_mut().show(k);
        self.flush(ui);
    }

    fn flush_ticked(&mut self, ui: &OutputUi) {
        if !self.feed.is_empty() {
            let mut l = self.lines.borrow_mut();
            for _ in 0..FEED_TICK.min(self.feed.len()) {
                if let Some((source, line)) = self.feed.pop_front() {
                    l.add(source, &line);
                }
            }
        }
        self.flush(ui);
        self.test_go(ui);
    }

    fn go_to_clicked(&mut self, ui: &OutputUi) {
        self.go(ui);
    }

    fn line_opened(&mut self, ui: &OutputUi) {
        self.go(ui);
    }

    fn copy_all_clicked(&mut self, _ui: &OutputUi) {
        crate::host::set_clipboard_text(&self.lines.borrow().text());
    }

    fn clear_all_clicked(&mut self, ui: &OutputUi) {
        self.lines.borrow_mut().clear();
        self.flush(ui);
    }
}

/// A new line as the box holds it.
#[cfg(windows)]
const NL: &str = "\r\n";
#[cfg(not(windows))]
const NL: &str = "\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_of_rust_msvc_and_panics() {
        let p = places(r"  --> src\main.rs:4:13");
        assert_eq!(p[0], Place { file: r"src\main.rs".into(), line: 4, column: 13 });
        assert_eq!(places("thread 'main' panicked at src/main.rs:9:5:")[0], Place { file: "src/main.rs".into(), line: 9, column: 5 });
        assert_eq!(places(r"C:\work\app.cs(27,3): error CS1002")[0], Place { file: r"C:\work\app.cs".into(), line: 27, column: 3 });
        assert_eq!(places("lib.rs:8")[0], Place { file: "lib.rs".into(), line: 8, column: 1 });
        // a drive's colon is not a line's; a line with no file names none
        assert!(places(r"C:\work").is_empty());
        assert!(places("error: 3 errors; warning: 2").is_empty());
        assert!(places("   Compiling demo v0.1.0").is_empty());
        assert!(places("").is_empty());
        assert!(places("line 3:4").is_empty(), "{:?}", places("line 3:4"));
    }

    #[test]
    fn a_path_with_spaces_or_thai_is_read_from_its_start() {
        let p = places(r"  --> D:\งาน ไผ่\demo\src\ร้าน.rs:12:9");
        // the nearest word first, then with the words before it: the one that is a file is taken by `find`
        assert_eq!(p[0].file, r"ไผ่\demo\src\ร้าน.rs");
        assert!(p.iter().any(|x| x.file == r"D:\งาน ไผ่\demo\src\ร้าน.rs" && x.line == 12 && x.column == 9), "{p:?}");
        assert!(!p.iter().any(|x| x.file.starts_with("-->")), "{p:?}");
        assert_eq!(named(r"  --> D:\งาน ไผ่\demo\src\ร้าน.rs:12:9"), r"D:\งาน ไผ่\demo\src\ร้าน.rs");
        assert_eq!(named("  --> src/main.rs:4:1"), "src/main.rs");
        let dir = std::env::temp_dir().join(format!("phai-output-test-{}", std::process::id())).join("งาน ไผ่").join("src");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("ร้าน.rs");
        std::fs::write(&f, "fn main() {}\n").unwrap();
        let line = format!("warning: unused\n  --> {}:12:9", f.display());
        let found = find(line.lines().nth(1).unwrap(), &[]).expect("the file with a space and Thai in its path");
        assert_eq!(found, (f.clone(), 12, 9));
        // a relative path from the project's folder
        let base = dir.parent().unwrap().to_path_buf();
        assert_eq!(find("  --> src/ร้าน.rs:3:1", &[PathBuf::from("/nowhere"), base.clone()]), Some((base.join("src/ร้าน.rs"), 3, 1)));
        assert_eq!(find("  --> src/none.rs:3:1", &[base]), None, "no such file");
        let _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn every_sample_line_is_read_without_a_fault() {
        let bases = [std::env::temp_dir()];
        for (_, line) in sample_lines(3) {
            let line = line.as_str();
            let _ = (places(line), named(line), find(line, &bases));
        }
    }

    #[test]
    fn the_line_at_a_caret() {
        let text = "one\r\nสอง ไผ่\r\nthree";
        assert_eq!(line_at(text, 0), "one");
        assert_eq!(line_at(text, 3), "one");
        assert_eq!(line_at(text, 5), "สอง ไผ่");
        assert_eq!(line_at(text, 9), "สอง ไผ่");
        assert_eq!(line_at(text, 1000), "three");
        assert_eq!(line_at("a\nb", 2), "b");
        assert_eq!(line_at("", 0), "");
    }

    #[test]
    fn a_very_long_line_is_cut_and_new_lines_inside_one_go() {
        let long = "ไ".repeat(LINE_MOST + 10);
        let k = kept(&long);
        assert_eq!(k.chars().count(), LINE_MOST + 1);
        assert!(k.ends_with('…'));
        assert_eq!(kept("a\r\nb\n"), "a b");
    }

    #[test]
    fn lines_reach_the_box_in_one_piece_and_a_source_turns_it() {
        let mut l = Lines::default();
        assert_eq!(l.take(), Change::None, "nothing yet");
        l.add(OUT_BUILD, "a");
        l.add(OUT_DEBUG, "b");
        assert_eq!(l.take(), Change::Add(format!("a{NL}b{NL}")));
        assert_eq!(l.take(), Change::None);
        l.show(OUT_BUILD);
        assert_eq!(l.take(), Change::All(format!("a{NL}")));
        // a line of another source while one is shown: the drop-down turns to it, the box filled with its lines
        l.add(OUT_DEBUG, "c");
        assert_eq!(l.turned(), Some(OUT_DEBUG));
        assert_eq!(l.take(), Change::All(format!("b{NL}c{NL}")));
        assert_eq!(l.last(OUT_DEBUG, 1), vec!["c".to_string()]);
        l.clear_source(OUT_DEBUG);
        assert_eq!(l.take(), Change::All(String::new()));
        l.show(0);
        assert_eq!(l.take(), Change::All(format!("a{NL}")));
        l.clear();
        assert_eq!(l.take(), Change::All(String::new()));
    }

    /// `n` lines added, the box taken every 500: (most lines in the box, times filled again, time taken).
    fn add_lines(n: usize) -> (Lines, usize, usize, std::time::Duration) {
        let mut l = Lines::default();
        let _ = l.take();
        let started = std::time::Instant::now();
        let (mut in_box, mut refills, mut most) = (0usize, 0, 0);
        for k in 0..n {
            l.add(OUT_BUILD, &format!("line {k}"));
            // the form's timer: a few times a second, here every 500 lines
            if k % 500 == 0 {
                match l.take() {
                    Change::Add(s) => in_box += s.matches('\n').count(),
                    Change::All(s) => {
                        refills += 1;
                        in_box = s.matches('\n').count();
                    }
                    Change::None => {}
                }
                most = most.max(in_box);
            }
        }
        let took = started.elapsed();
        (l, most, refills, took)
    }

    /// 100,000 lines: kept to the last OUT_KEEP, the box filled again now and then, never with more than half as
    /// many again as are kept; each line costs the same however many came before: four times the lines take
    /// well under the sixteen times a square would (checked so, not against seconds: an absolute 2 s failed
    /// while other sessions built on the machine, 2026-12-18: 5.3 s, under a second alone).
    #[test]
    fn a_hundred_thousand_lines_stay_bounded_and_quick() {
        let (l, most, refills, _) = add_lines(100_000);
        assert_eq!(l.lines.len(), OUT_KEEP);
        assert!(most <= OUT_KEEP + OUT_KEEP / 2, "{most}");
        assert!((1..=10).contains(&refills), "{refills}");
        assert_eq!(l.last(OUT_BUILD, 1), vec!["line 99999".to_string()]);
        let time = |n| add_lines(n).3.min(add_lines(n).3);
        let (quarter, all) = (time(25_000), time(100_000));
        assert!(all < quarter * 10 + std::time::Duration::from_millis(50), "a quarter {quarter:?}, all {all:?}");
    }
}
