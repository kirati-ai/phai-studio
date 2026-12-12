//! What editing does, apart from how it looks: a caret and a selection over a [`Buffer`], the
//! commands Monaco's keyboard gives (by character, word, line, page; with Shift to select), typing
//! that keeps the line's indent, and undo that takes back a run of typing at once.
//!
//! The caret never stops inside a character, nor between a Thai consonant and the vowel or tone
//! mark written over or under it: those marks join the character before, as a reader sees them.

use crate::buffer::Buffer;

/// Marks that sit on the character before: Thai vowels and tones above and below, combining
/// accents, variation selectors and the zero-width joiner.
pub fn joins_previous(c: char) -> bool {
    matches!(c as u32, 0x0E31 | 0x0E34..=0x0E3A | 0x0E47..=0x0E4E | 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x20D0..=0x20FF | 0xFE00..=0xFE0F | 0x200D)
}

/// The next place the caret may stop after byte `at` in `s`.
pub fn next_stop(s: &str, at: usize) -> usize {
    let mut it = s[at..].char_indices().skip(1);
    for (i, c) in it.by_ref() {
        if !joins_previous(c) {
            return at + i;
        }
    }
    s.len()
}

/// The place before byte `at` in `s` where the caret may stop.
pub fn prev_stop(s: &str, at: usize) -> usize {
    let mut i = at;
    while i > 0 {
        i -= 1;
        while !s.is_char_boundary(i) {
            i -= 1;
        }
        let c = s[i..].chars().next().unwrap_or(' ');
        if !joins_previous(c) {
            return i;
        }
    }
    0
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[derive(Clone, Debug, PartialEq)]
struct Edit {
    at: usize,
    removed: String,
    inserted: String,
    /// Where the caret and anchor were before.
    caret_before: (usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up,
    Down,
    Home,
    End,
    Top,
    Bottom,
    PageUp(usize),
    PageDown(usize),
}

pub struct Model {
    pub buf: Buffer,
    /// Byte offset of the caret.
    pub caret: usize,
    /// The other end of the selection; equal to `caret` when nothing is selected.
    pub anchor: usize,
    /// The column a run of Up and Down keeps to, in characters.
    goal: Option<usize>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    /// The undo step typing is adding to, if any.
    typing: bool,
    pub dirty: bool,
    /// More carets, each with its selection's other end: (caret, anchor). Typing goes to all.
    pub extra: Vec<(usize, usize)>,
    /// A snippet being filled in: Tab goes to its next field.
    pub snippet: Option<SnippetRun>,
}

/// A snippet's fields being filled in, as Visual Studio's: each field's places (a field written
/// twice changes in both), the one the caret is in, where the caret goes at the end.
#[derive(Clone, Debug, PartialEq)]
pub struct SnippetRun {
    fields: Vec<Vec<(usize, usize)>>,
    current: usize,
    end: usize,
    /// The text's length when the caret came into the current field: what was typed since is
    /// the field's new length.
    len_at: usize,
}

/// A snippet's code, parsed: its text with the markers taken out, each field's number and place
/// in it, and where `$0` was. `${1:name}` is field 1 with `name` in it; `$1` an empty one.
pub fn parse_snippet(body: &str) -> (String, Vec<(usize, usize, usize)>, Option<usize>) {
    let mut text = String::new();
    let mut fields = Vec::new();
    let mut zero = None;
    let mut rest = body;
    while let Some(i) = rest.find('$') {
        text.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(inner) = after.strip_prefix('{') {
            let close = inner.find('}').unwrap_or(inner.len());
            let spec = &inner[..close];
            let (num, default) = spec.split_once(':').unwrap_or((spec, ""));
            if let Ok(n) = num.parse::<usize>() {
                let start = text.len();
                text.push_str(default);
                if n == 0 { zero = Some(start) } else { fields.push((n, start, text.len())) }
            } else {
                text.push_str(&rest[i..i + 2 + close + 1]);
            }
            rest = &inner[(close + 1).min(inner.len())..];
        } else {
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            match digits.parse::<usize>() {
                Ok(0) => zero = Some(text.len()),
                Ok(n) => fields.push((n, text.len(), text.len())),
                Err(_) => text.push('$'),
            }
            rest = &after[digits.len()..];
        }
    }
    text.push_str(rest);
    (text, fields, zero)
}

/// Phai's snippets that use the prelude's short names (`message_box`, `DialogResult`, `tf`).
const PRELUDE_SNIPPETS: [&str; 3] = ["dialog", "status", "now"];

/// Where `use phai_ui::prelude::*;` goes in a file: before its first `use`, else after its doc
/// lines and inner attributes.
fn prelude_place(text: &str) -> usize {
    let mut pos = 0;
    let mut header = 0;
    let mut in_header = true;
    for line in text.split_inclusive('\n') {
        if line.starts_with("use ") {
            return pos;
        }
        let l = line.trim_start();
        if in_header && (l.starts_with("//!") || l.starts_with("#![")) {
            header = pos + line.len();
        } else {
            in_header = false;
        }
        pos += line.len();
    }
    header
}

/// The `"` in `s` that open or close a string - not those after a backslash.
fn unescaped_quotes(s: &str) -> usize {
    let mut n = 0;
    let mut escaped = false;
    for c in s.chars() {
        match c {
            '\\' if !escaped => escaped = true,
            '"' if !escaped => n += 1,
            _ => escaped = false,
        }
        if c != '\\' {
            escaped = false;
        }
    }
    n
}

/// The snippets the person keeps of their own (Tools > Code Snippets), beside the built-in ones.
static USER_SNIPPETS: std::sync::RwLock<Vec<(String, String)>> = std::sync::RwLock::new(Vec::new());

pub fn set_user_snippets(list: Vec<(String, String)>) {
    *USER_SNIPPETS.write().unwrap_or_else(|e| e.into_inner()) = list;
}

/// Every snippet: the person's first (one of theirs takes the place of a built-in of its word),
/// then the built-in ones.
pub fn all_snippets() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = USER_SNIPPETS.read().unwrap_or_else(|e| e.into_inner()).clone();
    for (w, b) in SNIPPETS {
        if !out.iter().any(|(x, _)| x == w) {
            out.push((w.to_string(), b.to_string()));
        }
    }
    out
}

impl Model {
    pub fn new(text: &str) -> Model {
        Model { buf: Buffer::new(text), caret: 0, anchor: 0, goal: None, undo: vec![], redo: vec![], typing: false, dirty: false, extra: vec![], snippet: None }
    }

    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected_text(&self) -> String {
        let (a, b) = self.selection();
        self.buf.slice(a, b)
    }

    /// Replaces the selection with `text`; `typing` joins it to the undo step before.
    fn replace(&mut self, text: &str, typing: bool) {
        let (a, b) = self.selection();
        let before = (self.caret, self.anchor);
        let removed = self.buf.delete(a, b - a);
        self.buf.insert(a, text);
        let joined = typing && self.typing && removed.is_empty() && self.undo.last().is_some_and(|e| e.at + e.inserted.len() == a && !text.contains('\n'));
        if joined {
            self.undo.last_mut().unwrap().inserted.push_str(text);
        } else {
            self.undo.push(Edit { at: a, removed, inserted: text.to_string(), caret_before: before });
        }
        self.typing = typing;
        self.redo.clear();
        self.caret = a + text.len();
        self.anchor = self.caret;
        self.goal = None;
        self.dirty = true;
    }

    /// Typed text. A new line keeps the indent of the line it breaks; a `}` typed at the start of
    /// an indented line takes one level of indent back.
    pub fn type_text(&mut self, text: &str) {
        if text == "\n" {
            let (line, col) = self.buf.position(self.selection().0);
            let current = self.buf.line(line);
            let mut indent: String = current.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            // What is before the caret decides: a line broken before its `{` is not opening one.
            let before = current[..col].trim_end();
            if before.ends_with('{') || before.ends_with('(') || before.ends_with('[') {
                indent.push_str(&crate::prefs::indent());
            }
            if indent.len() > col {
                indent.truncate(col);
            }
            // Enter between a pair just opened - `{|}` - puts the closer on a line of its own
            // under the opener, the caret on an indented line between, as Visual Studio does.
            let opener = before.chars().last();
            let closer = current[col..].chars().next();
            if self.caret == self.anchor && matches!((opener, closer), (Some('{'), Some('}')) | (Some('('), Some(')')) | (Some('['), Some(']'))) {
                let base: String = current.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
                let at = self.caret;
                self.replace(&format!("\n{indent}\n{base}"), false);
                self.caret = at + 1 + indent.len();
                self.anchor = self.caret;
                return;
            }
            self.replace(&format!("\n{indent}"), false);
            return;
        }
        if text == "}" && self.caret == self.anchor {
            let (line, col) = self.buf.position(self.caret);
            let before = &self.buf.line(line)[..col];
            // One level back: a tab, or the spaces a level is.
            let level = crate::prefs::get().tab_size;
            if before.ends_with('\t') && before.chars().all(|c| c == ' ' || c == '\t') {
                self.anchor = self.caret - 1;
            } else if before.len() >= level && before.chars().all(|c| c == ' ') {
                self.anchor = self.caret - level;
            }
        }
        self.replace(text, true);
    }

    /// Text put in all at once - pasted, or a tab's spaces.
    pub fn insert(&mut self, text: &str) {
        self.replace(text, false);
    }

    /// Ctrl+/: the chosen lines (or the caret's) commented with `mark`, or - when every one that is
    /// not blank already is - uncommented. The comment goes at the lines' least indent, as Visual
    /// Studio puts it; one undo step, and the selection keeps to the same lines.
    pub fn toggle_comment(&mut self, mark: &str) {
        self.comment_lines(mark, None);
    }

    /// Ctrl+K, Ctrl+C (`Some(true)`): the chosen lines commented, even those that already are, as
    /// Visual Studio's Comment Selection; Ctrl+K, Ctrl+U (`Some(false)`): one comment taken off
    /// each line that has one. `None` toggles, as Ctrl+/.
    pub fn set_comment(&mut self, mark: &str, on: bool) {
        self.comment_lines(mark, Some(on));
    }

    fn comment_lines(&mut self, mark: &str, want: Option<bool>) {
        let (a, b) = self.selection();
        let first = self.buf.position(a).0;
        let (mut last, last_col) = self.buf.position(b);
        if last > first && last_col == 0 {
            last -= 1;
        }
        let lines: Vec<String> = (first..=last).map(|i| self.buf.line(i)).collect();
        let filled: Vec<&String> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
        if filled.is_empty() {
            return;
        }
        let commented = match want {
            Some(on) => !on,
            None => filled.iter().all(|l| l.trim_start().starts_with(mark)),
        };
        let indent = filled.iter().map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
        let start = self.buf.line_start(first);
        let end = self.buf.line_start(last) + lines.last().map(|l| l.len()).unwrap_or(0);
        let mut spans: Vec<(usize, usize, String)> = Vec::new();
        for (k, l) in lines.iter().enumerate() {
            if l.trim().is_empty() {
                continue;
            }
            let at = self.buf.line_start(first + k);
            let close = comment_close(mark);
            if commented {
                let i = l.len() - l.trim_start().len();
                if !l[i..].starts_with(mark) {
                    continue;
                }
                let gone = if l[i + mark.len()..].starts_with(' ') { mark.len() + 1 } else { mark.len() };
                spans.push((at + i, at + i + gone, String::new()));
                // a comment with an end (`<?# ... ?>`): the end goes too
                let body = l.trim_end();
                if !close.is_empty() && body.ends_with(close) && body.len() >= i + gone + close.len() {
                    let end = body.len() - close.len();
                    let from = if body[..end].ends_with(' ') && end > i + gone { end - 1 } else { end };
                    spans.push((at + from, at + body.len(), String::new()));
                }
            } else {
                spans.push((at + indent, at + indent, format!("{mark} ")));
                if !close.is_empty() {
                    let body_end = l.trim_end().len();
                    spans.push((at + body_end, at + body_end, format!(" {close}")));
                }
            }
        }
        if spans.is_empty() {
            return;
        }
        let refs: Vec<(usize, usize, &str)> = spans.iter().map(|(a, b, t)| (*a, *b, t.as_str())).collect();
        let whole = self.caret != self.anchor;
        self.edit_many(&refs);
        if whole {
            let delta: isize = spans.iter().map(|(a, b, t)| t.len() as isize - (b - a) as isize).sum();
            self.anchor = start;
            self.caret = ((end as isize) + delta).max(start as isize) as usize;
        }
    }

    /// Several changes at once - a rename - as one undo step: `(from, to, new text)` in byte
    /// offsets of the text as it is, not overlapping. The caret keeps its place among them.
    pub fn edit_many(&mut self, spans: &[(usize, usize, &str)]) {
        if spans.is_empty() {
            return;
        }
        let mut spans = spans.to_vec();
        spans.sort_by_key(|s| s.0);
        let lo = spans[0].0;
        let hi = spans.iter().map(|s| s.1).max().unwrap_or(lo).min(self.buf.len());
        let old = self.buf.slice(lo, hi);
        let mut new = String::with_capacity(old.len());
        let mut at = lo;
        let mut caret = self.caret;
        let shift = |c: usize, a: usize, b: usize, t: &str| -> usize {
            if c >= b {
                c + t.len() - (b - a)
            } else if c > a {
                a + t.len().min(c - a)
            } else {
                c
            }
        };
        for &(a, b, t) in spans.iter().rev() {
            caret = shift(caret, a, b, t);
        }
        for &(a, b, t) in &spans {
            if a < at || b > hi {
                continue;
            }
            new.push_str(&old[at - lo..a - lo]);
            new.push_str(t);
            at = b;
        }
        new.push_str(&old[at - lo..]);
        self.anchor = lo;
        self.caret = hi;
        self.replace(&new, false);
        self.caret = caret.min(self.buf.len());
        self.anchor = self.caret;
    }

    /// A bracket or a quote typed in code, as Visual Studio Code pairs them: `(` makes `()` with the
    /// caret between, a closer typed just before the same closer steps over it, a selection is
    /// wrapped. False when `ch` is not one of them, or pairing would get in the way (in a
    /// comment, in a string, before a word) - then it is typed as it is.
    pub fn type_paired(&mut self, ch: char) -> bool {
        if !self.extra.is_empty() {
            return false;
        }
        let (line, col) = self.buf.position(self.caret);
        let text = self.buf.line(line);
        let (before, after) = (&text[..col], &text[col..]);
        let next = after.chars().next();
        let prev = before.chars().last();
        let in_string = unescaped_quotes(before) % 2 == 1;
        let in_comment = !in_string && before.contains("//");
        if in_comment {
            return false;
        }
        // A closer typed where the same closer already is: over it, nothing added.
        if self.caret == self.anchor && matches!(ch, ')' | ']' | '}' | '"') && next == Some(ch) && (ch != '"' || in_string) {
            self.caret += 1;
            self.anchor = self.caret;
            self.typing = false;
            return true;
        }
        let close = match ch {
            '(' => ')',
            '[' => ']',
            '{' => '}',
            '"' => '"',
            _ => return false,
        };
        // A selection wrapped: `(chosen)`, chosen still.
        if self.caret != self.anchor {
            let (a, b) = self.selection();
            let inner = self.buf.slice(a, b);
            self.replace_range(a, b, &format!("{ch}{inner}{close}"), b + 1, a + 1);
            return true;
        }
        if in_string && ch != '"' {
            return false;
        }
        let next_ok = next.is_none_or(|c| c.is_whitespace() || matches!(c, ')' | ']' | '}' | ';' | ',' | '.'));
        let prev_ok = ch != '"' || prev.is_none_or(|c| !(c.is_alphanumeric() || c == '"' || c == '\\'));
        if !next_ok || !prev_ok || in_string {
            return false;
        }
        self.type_text(&format!("{ch}{close}"));
        self.caret -= close.len_utf8();
        self.anchor = self.caret;
        true
    }

    /// Backspace between an empty pair - `(|)`, `""` - takes both. False elsewhere.
    pub fn backspace_pair(&mut self) -> bool {
        if self.caret != self.anchor || self.caret == 0 || !self.extra.is_empty() {
            return false;
        }
        let (line, col) = self.buf.position(self.caret);
        let text = self.buf.line(line);
        let (prev, next) = (text[..col].chars().last(), text[col..].chars().next());
        let paired = matches!((prev, next), (Some('('), Some(')')) | (Some('['), Some(']')) | (Some('{'), Some('}')) | (Some('"'), Some('"')));
        if !paired {
            return false;
        }
        let at = self.caret - 1;
        self.replace_range(at, self.caret + 1, "", at, at);
        true
    }

    pub fn backspace(&mut self) {
        if self.caret == self.anchor {
            if self.caret == 0 {
                return;
            }
            let (line, col) = self.buf.position(self.caret);
            let s = self.buf.line(line);
            // Within leading spaces, back one indent level at a time.
            let before = &s[..col];
            if col > 0 && before.chars().all(|c| c == ' ') {
                let to = (col - 1) / 4 * 4;
                self.anchor = self.caret - (col - to);
            } else if col == 0 {
                self.anchor = self.caret - 1;
            } else {
                self.anchor = self.buf.line_start(line) + prev_stop(&s, col);
            }
        }
        self.replace("", false);
    }

    pub fn delete_forward(&mut self) {
        if self.caret == self.anchor {
            if self.caret >= self.buf.len() {
                return;
            }
            let (line, col) = self.buf.position(self.caret);
            let s = self.buf.line(line);
            self.anchor = if col >= s.len() { self.caret + 1 } else { self.buf.line_start(line) + next_stop(&s, col) };
        }
        self.replace("", false);
    }

    /// Moves the caret; with `select` the anchor stays and the selection grows.
    pub fn move_caret(&mut self, m: Move, select: bool) {
        let (line, col) = self.buf.position(self.caret);
        let s = self.buf.line(line);
        let start = self.buf.line_start(line);
        let chars_before = s[..col].chars().filter(|c| !joins_previous(*c)).count();
        let collapsed = self.caret == self.anchor;
        let to = match m {
            // Without Shift, Left and Right first close a selection on its side.
            Move::Left if !select && !collapsed => self.selection().0,
            Move::Right if !select && !collapsed => self.selection().1,
            Move::Left => {
                if col == 0 {
                    self.caret.saturating_sub(1)
                } else {
                    start + prev_stop(&s, col)
                }
            }
            Move::Right => {
                if col >= s.len() {
                    (self.caret + 1).min(self.buf.len())
                } else {
                    start + next_stop(&s, col)
                }
            }
            Move::WordLeft => {
                if col == 0 {
                    self.caret.saturating_sub(1)
                } else {
                    let chars: Vec<(usize, char)> = s[..col].char_indices().collect();
                    let mut k = chars.len();
                    while k > 0 && chars[k - 1].1.is_whitespace() {
                        k -= 1;
                    }
                    let word = k > 0 && is_word(chars[k - 1].1);
                    while k > 0 && !chars[k - 1].1.is_whitespace() && is_word(chars[k - 1].1) == word {
                        k -= 1;
                    }
                    start + chars.get(k).map(|(i, _)| *i).unwrap_or(0)
                }
            }
            Move::WordRight => {
                if col >= s.len() {
                    (self.caret + 1).min(self.buf.len())
                } else {
                    let rest: Vec<(usize, char)> = s[col..].char_indices().collect();
                    let mut k = 0;
                    let word = is_word(rest[0].1);
                    while k < rest.len() && !rest[k].1.is_whitespace() && is_word(rest[k].1) == word {
                        k += 1;
                    }
                    while k < rest.len() && rest[k].1.is_whitespace() {
                        k += 1;
                    }
                    start + col + rest.get(k).map(|(i, _)| *i).unwrap_or(s.len() - col)
                }
            }
            Move::Up | Move::Down | Move::PageUp(_) | Move::PageDown(_) => {
                let goal = *self.goal.get_or_insert(chars_before);
                let target = match m {
                    Move::Up => line.checked_sub(1),
                    Move::Down => (line + 1 < self.buf.line_count()).then_some(line + 1),
                    Move::PageUp(n) => Some(line.saturating_sub(n)),
                    Move::PageDown(n) => Some((line + n).min(self.buf.line_count() - 1)),
                    _ => None,
                };
                let to = match target {
                    None if m == Move::Up => 0,
                    None => self.buf.len(),
                    Some(t) => {
                        let ts = self.buf.line(t);
                        let mut at = 0;
                        for _ in 0..goal {
                            if at >= ts.len() {
                                break;
                            }
                            at = next_stop(&ts, at);
                        }
                        self.buf.line_start(t) + at
                    }
                };
                self.caret = to;
                if !select {
                    self.anchor = to;
                }
                self.typing = false;
                return;
            }
            Move::Home => {
                // First to the line's first word, then to its very start.
                let indent = s.len() - s.trim_start().len();
                if col == indent {
                    start
                } else {
                    start + indent
                }
            }
            Move::End => start + s.len(),
            Move::Top => 0,
            Move::Bottom => self.buf.len(),
        };
        self.caret = to;
        if !select {
            self.anchor = to;
        }
        self.goal = None;
        self.typing = false;
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.buf.len();
    }

    /// The word around byte `at` - a double-click.
    pub fn select_word(&mut self, at: usize) {
        let (line, col) = self.buf.position(at);
        let s = self.buf.line(line);
        let start = self.buf.line_start(line);
        let mut a = col;
        while a > 0 {
            let p = prev_stop(&s, a);
            if !s[p..].chars().next().is_some_and(is_word) {
                break;
            }
            a = p;
        }
        let mut b = col;
        while b < s.len() && s[b..].chars().next().is_some_and(is_word) {
            b = next_stop(&s, b);
        }
        self.anchor = start + a;
        self.caret = start + b;
    }

    /// Whether there is a change Undo would take back.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn undo(&mut self) {
        let Some(e) = self.undo.pop() else { return };
        self.buf.delete(e.at, e.inserted.len());
        self.buf.insert(e.at, &e.removed);
        (self.caret, self.anchor) = e.caret_before;
        self.redo.push(e);
        self.typing = false;
        self.dirty = true;
    }

    pub fn redo(&mut self) {
        let Some(e) = self.redo.pop() else { return };
        self.buf.delete(e.at, e.removed.len());
        self.buf.insert(e.at, &e.inserted);
        self.caret = e.at + e.inserted.len();
        self.anchor = self.caret;
        self.undo.push(e);
        self.typing = false;
        self.dirty = true;
    }

    /// The whole text made `new` - Format Document - as one undo step: only the part between what
    /// stays the same at the start and the end is replaced, so the caret keeps its place.
    pub fn replace_whole(&mut self, new: &str) -> bool {
        let old = self.buf.text();
        if old == new {
            return false;
        }
        let pre = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count();
        let pre = (0..=pre).rev().find(|i| old.is_char_boundary(*i) && new.is_char_boundary(*i)).unwrap_or(0);
        let max_suf = (old.len() - pre).min(new.len() - pre);
        let suf = old.bytes().rev().zip(new.bytes().rev()).take(max_suf).take_while(|(a, b)| a == b).count();
        let suf = (0..=suf).rev().find(|i| old.is_char_boundary(old.len() - i) && new.is_char_boundary(new.len() - i)).unwrap_or(0);
        let span = (pre, old.len() - suf, &new[pre..new.len() - suf]);
        self.edit_many(&[span]);
        true
    }

    /// Every caret with its selection, the main one first: (caret, anchor).
    pub fn carets(&self) -> Vec<(usize, usize)> {
        std::iter::once((self.caret, self.anchor)).chain(self.extra.iter().copied()).collect()
    }

    /// One change at every caret, as one undo step: `change` gives each caret's span to replace
    /// (from, to) and its text; afterwards each caret sits after its new text.
    fn at_every_caret(&mut self, change: impl Fn(&Model, usize, usize) -> (usize, usize, String)) {
        let all = self.carets();
        let mut spans: Vec<(usize, usize, String, usize)> = all.iter().enumerate().map(|(k, &(c, a))| {
            let (from, to, text) = change(self, c, a);
            (from, to, text, k)
        }).collect();
        spans.sort_by_key(|s| s.0);
        // Spans that run into each other: the later one goes.
        let mut kept: Vec<(usize, usize, String, usize)> = Vec::new();
        for s in spans {
            if kept.last().is_some_and(|l| s.0 < l.1) {
                continue;
            }
            kept.push(s);
        }
        let refs: Vec<(usize, usize, &str)> = kept.iter().map(|(a, b, t, _)| (*a, *b, t.as_str())).collect();
        self.edit_many(&refs);
        // Where each caret is now: after its text, every earlier change counted.
        let mut shift: isize = 0;
        let mut placed: Vec<(usize, usize)> = vec![(0, 0); all.len()];
        let mut got = vec![false; all.len()];
        for (a, b, t, k) in &kept {
            let at = (*a as isize + shift) as usize + t.len();
            placed[*k] = (at, at);
            got[*k] = true;
            shift += t.len() as isize - (*b - *a) as isize;
        }
        let main = if got[0] { placed[0] } else { (self.caret, self.caret) };
        self.caret = main.0.min(self.buf.len());
        self.anchor = self.caret;
        self.extra = (1..all.len()).filter(|k| got[*k]).map(|k| placed[k]).collect();
        self.typing = false;
    }

    /// Typed with several carets: the text at each.
    pub fn type_all(&mut self, text: &str) {
        let t = text.to_string();
        self.at_every_caret(|_, c, a| (c.min(a), c.max(a), t.clone()));
    }

    /// Backspace with several carets: each selection, or the character before each caret.
    pub fn backspace_all(&mut self) {
        self.at_every_caret(|m, c, a| {
            if c != a {
                return (c.min(a), c.max(a), String::new());
            }
            let (line, col) = m.buf.position(c);
            let s = m.buf.line(line);
            let from = if col > 0 { m.buf.line_start(line) + prev_stop(&s, col) } else { c.saturating_sub(1) };
            (from, c, String::new())
        });
    }

    /// Delete with several carets: each selection, or the character after each caret.
    pub fn delete_all(&mut self) {
        self.at_every_caret(|m, c, a| {
            if c != a {
                return (c.min(a), c.max(a), String::new());
            }
            let (line, col) = m.buf.position(c);
            let s = m.buf.line(line);
            let to = if col < s.len() { m.buf.line_start(line) + next_stop(&s, col) } else { (c + 1).min(m.buf.len()) };
            (c, to, String::new())
        });
    }

    /// Shift+Alt+.: the next place the selection's words are, chosen too, with a caret of its own.
    pub fn add_next_match(&mut self) -> bool {
        let (a, b) = self.selection();
        if a == b {
            return false;
        }
        let word = self.buf.slice(a, b);
        let text = self.buf.text();
        let last = self.carets().iter().map(|(c, an)| (*c).max(*an)).max().unwrap_or(b);
        let found = text[last..].find(&word).map(|i| last + i).or_else(|| text.find(&word));
        match found {
            Some(at) if !self.carets().iter().any(|(c, an)| (*c).min(*an) == at) => {
                // The newest becomes the main caret, as Visual Studio does.
                self.extra.push((self.caret, self.anchor));
                self.anchor = at;
                self.caret = at + word.len();
                true
            }
            _ => false,
        }
    }

    /// Alt+drag: a box from (line, column) to (line, column), byte columns clamped to each line -
    /// a caret and selection on every line of it, the last line's the main one.
    pub fn box_select(&mut self, from: (usize, usize), to: (usize, usize)) {
        let (l0, l1) = (from.0.min(to.0), from.0.max(to.0));
        let mut sels = Vec::new();
        for l in l0..=l1 {
            let s = self.buf.line(l);
            let clamp = |chars: usize| s.char_indices().nth(chars).map(|(i, _)| i).unwrap_or(s.len());
            let start = self.buf.line_start(l);
            sels.push((start + clamp(to.1), start + clamp(from.1)));
        }
        let main = if to.0 >= from.0 { sels.pop() } else { Some(sels.remove(0)) };
        if let Some((c, a)) = main {
            self.caret = c;
            self.anchor = a;
        }
        self.extra = sels;
    }

    /// Tab after a snippet's word: the word made its code, at the line's indent, the caret where
    /// the snippet says - one undo step. False when the word before the caret is no snippet's.
    pub fn expand_snippet(&mut self) -> bool {
        if self.caret != self.anchor {
            return false;
        }
        let (line, col) = self.buf.position(self.caret);
        let text = self.buf.line(line);
        let before = &text[..col];
        let start = before.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map(|(i, _)| i).unwrap_or(col);
        let word = &before[start..];
        // Only a word standing alone: `foo.fn` or `xfor` is not a snippet.
        if word.is_empty() || before[..start].chars().last().is_some_and(|c| c == '.' || c == ':' || c.is_alphanumeric()) {
            return false;
        }
        let Some((_, body)) = all_snippets().into_iter().find(|(k, _)| k == word) else { return false };
        let indent: String = text.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let (body, fields, zero) = parse_snippet(&body.replace('\n', &format!("\n{indent}")));
        let mut from = self.buf.line_start(line) + start;
        // Phai's own snippets speak the prelude's short names: its line put in when the file has
        // not got it, before the snippet - which moves down by as much.
        if PRELUDE_SNIPPETS.contains(&word) && !self.buf.text().contains("phai_ui::prelude::*") {
            let at = prelude_place(&self.buf.text());
            if at <= from {
                let line = "use phai_ui::prelude::*;\n";
                let word_end = self.caret;
                self.anchor = at;
                self.caret = at;
                self.insert(line);
                from += line.len();
                // Back to the end of the snippet's word, now that far down.
                self.caret = word_end + line.len();
            }
        }
        self.anchor = from;
        self.insert(&body);
        let end = from + zero.unwrap_or(body.len());
        // Its fields by number, each number's places together.
        let mut numbers: Vec<usize> = fields.iter().map(|f| f.0).collect();
        numbers.sort_unstable();
        numbers.dedup();
        let places: Vec<Vec<(usize, usize)>> = numbers.iter().map(|n| fields.iter().filter(|f| f.0 == *n).map(|f| (from + f.1, from + f.2)).collect()).collect();
        if places.is_empty() {
            self.caret = end;
            self.anchor = end;
            self.snippet = None;
        } else {
            let (a, b) = places[0][0];
            self.anchor = a;
            self.caret = b;
            self.snippet = Some(SnippetRun { fields: places, current: 0, end, len_at: self.buf.len() });
        }
        true
    }

    /// Tab in a snippet: what was typed in this field written in its other places too, then the
    /// next field chosen - or, after the last, the caret where the snippet ends. False when no
    /// snippet is being filled in, or the caret has left its field (the snippet is over then).
    pub fn next_snippet_field(&mut self) -> bool {
        let Some(mut run) = self.snippet.take() else { return false };
        let (s, e) = run.fields[run.current][0];
        let delta = self.buf.len() as isize - run.len_at as isize;
        let new_e = (e as isize + delta).max(s as isize) as usize;
        let (a, b) = self.selection();
        if a < s || b > new_e || new_e > self.buf.len() {
            return false;
        }
        // Everything after the field moves by what was typed in it.
        let shift = |p: usize, at: usize, by: isize| if p >= at { (p as isize + by) as usize } else { p };
        for (fi, places) in run.fields.iter_mut().enumerate() {
            for (pi, (x, y)) in places.iter_mut().enumerate() {
                if fi == run.current && pi == 0 {
                    *y = new_e;
                } else {
                    *x = shift(*x, e, delta);
                    *y = shift(*y, e, delta);
                }
            }
        }
        run.end = shift(run.end, e, delta);
        // The field's other places take its words, last first so the earlier places stay put.
        let words = self.buf.slice(s, new_e);
        let mut mirrors: Vec<(usize, usize)> = run.fields[run.current].iter().skip(1).copied().collect();
        mirrors.sort_by_key(|m| std::cmp::Reverse(m.0));
        for (x, y) in mirrors {
            let by = words.len() as isize - (y - x) as isize;
            self.replace_range(x, y, &words, self.caret, self.anchor);
            for (fi, places) in run.fields.iter_mut().enumerate() {
                for (px, py) in places.iter_mut() {
                    if fi == run.current && *px == x {
                        *py = x + words.len();
                    } else {
                        *px = shift(*px, y, by);
                        *py = shift(*py, y, by);
                    }
                }
            }
            run.end = shift(run.end, y, by);
        }
        run.current += 1;
        if run.current >= run.fields.len() {
            self.caret = run.end.min(self.buf.len());
            self.anchor = self.caret;
            return true;
        }
        let (a, b) = run.fields[run.current][0];
        self.anchor = a;
        self.caret = b;
        run.len_at = self.buf.len();
        self.snippet = Some(run);
        true
    }

    /// A second `:` typed after an event method's `ui` or `e` - `ui::`, which Rust does not take
    /// for a variable, though VB and C++ hands type it: true when the `:` before the caret follows
    /// one of those names standing alone, outside a comment or a string. The second `:` is then
    /// a `.`: `ui.`, and the list of what `ui` has.
    pub fn colon_after_variable(&self) -> bool {
        let (line, col) = self.buf.position(self.caret);
        let text = self.buf.line(line);
        let before = &text[..col];
        let Some(rest) = before.strip_suffix(':') else { return false };
        if before.contains("//") || before.matches('"').count() % 2 == 1 {
            return false;
        }
        ["ui", "e"].iter().any(|name| {
            rest.strip_suffix(name).is_some_and(|lead| !lead.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':'))
        })
    }

    /// C# and VB write a type's member with `.` - `MessageBoxButtons.YesNo` - where Rust writes
    /// `::`: true when the word before the caret is a type's name (CamelCase: a capital first and
    /// a small letter in it, not a CONSTANT) standing alone, outside a comment or a string. The
    /// `.` about to be typed is then `::`, and the list of what the type has.
    pub fn dot_after_type(&self) -> bool {
        let (line, col) = self.buf.position(self.caret);
        let before = &self.buf.line(line)[..col];
        if before.contains("//") || unescaped_quotes(before) % 2 == 1 {
            return false;
        }
        let start = before.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map(|i| i + 1).unwrap_or(0);
        let word = &before[start..];
        let lead = &before[..start];
        word.starts_with(|c: char| c.is_ascii_uppercase()) && word.chars().any(|c| c.is_lowercase()) && word != "Self" && !lead.ends_with('.') && !lead.ends_with('\'')
    }

    /// Whether the caret is where a call's next argument goes - just after its `(`, or after a
    /// `,` and at most one space - outside a comment or a string: there the list of what fits is
    /// shown at once, as Visual Studio does, with no letter typed. Not in a function's own
    /// parameters (`fn f(a, `), a tuple (`let (a, `), `if (` or a closure's `|(a, `.
    pub fn at_argument(&self) -> bool {
        let (line, col) = self.buf.position(self.caret);
        let here = &self.buf.line(line)[..col];
        let lead = here.strip_suffix(' ').unwrap_or(here);
        if !(lead.ends_with(',') || lead.ends_with('(') && lead.len() == here.len()) {
            return false;
        }
        // The open brackets before the caret, from up to 40 lines back; strings and comments
        // skipped.
        let from = self.buf.line_start(line.saturating_sub(40));
        let text = &self.buf.text()[from..self.caret];
        let mut open: Vec<(char, usize)> = Vec::new();
        let (mut string, mut comment, mut escaped) = (false, false, false);
        let mut prev = '\0';
        for (i, c) in text.char_indices() {
            if comment {
                comment = c != '\n';
            } else if string {
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    string = false;
                }
            } else if c == '/' && prev == '/' {
                comment = true;
            } else if c == '"' {
                string = true;
            } else if matches!(c, '(' | '[' | '{') {
                open.push((c, i));
            } else if matches!(c, ')' | ']' | '}') {
                open.pop();
            }
            prev = c;
        }
        if string || comment {
            return false;
        }
        let Some(&('(', at)) = open.last() else { return false };
        // A call: a name (or `>` of `::<T>`, `!` of a macro) just before the `(`.
        let before = text[..at].trim_end();
        let name_start = before.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map(|i| i + 1).unwrap_or(0);
        let name = &before[name_start..];
        if name.is_empty() {
            return before.ends_with('>') || before.ends_with('!');
        }
        if name.chars().next().is_some_and(|c| c.is_ascii_digit()) || ["if", "while", "match", "for", "in", "return", "let", "fn", "mut", "else"].contains(&name) {
            return false;
        }
        !before[..name_start].trim_end().ends_with("fn")
    }

    /// The lines the selection (or the caret) is on: a selection ending at a line's start leaves
    /// that line out.
    fn chosen_lines(&self) -> (usize, usize) {
        let (a, b) = self.selection();
        let first = self.buf.position(a).0;
        let (last, last_col) = self.buf.position(b);
        (first, if last > first && last_col == 0 { last - 1 } else { last })
    }

    /// Replaces `from..to` with `text` as one undo step, then puts the caret and anchor where
    /// asked; undo brings back the selection as it was.
    fn replace_range(&mut self, from: usize, to: usize, text: &str, caret: usize, anchor: usize) {
        let before = (self.caret, self.anchor);
        self.anchor = from;
        self.caret = to;
        self.replace(text, false);
        if let Some(e) = self.undo.last_mut() {
            e.caret_before = before;
        }
        self.caret = caret.min(self.buf.len());
        self.anchor = anchor.min(self.buf.len());
    }

    /// Alt+Up and Alt+Down: the chosen lines swap places with the line above or below; the
    /// selection goes with them. False at the top or bottom, where nothing moves.
    pub fn move_lines(&mut self, up: bool) -> bool {
        let (first, last) = self.chosen_lines();
        let count = self.buf.line_count();
        if (up && first == 0) || (!up && last + 1 >= count) {
            return false;
        }
        let block_start = self.buf.line_start(first);
        let block_end = self.buf.line_start(last) + self.buf.line(last).len();
        let block = self.buf.slice(block_start, block_end);
        let (caret, anchor) = (self.caret, self.anchor);
        if up {
            let other = self.buf.line(first - 1);
            let from = self.buf.line_start(first - 1);
            let shift = other.len() + 1;
            self.replace_range(from, block_end, &format!("{block}
{other}"), caret - shift, anchor - shift);
        } else {
            let other = self.buf.line(last + 1);
            let to = self.buf.line_start(last + 1) + other.len();
            let shift = other.len() + 1;
            self.replace_range(block_start, to, &format!("{other}
{block}"), caret + shift, anchor + shift);
        }
        true
    }

    /// Ctrl+D: the chosen lines again below them - or, when a part of one line is chosen, that
    /// part again after itself - and the copy chosen, as Visual Studio does.
    pub fn duplicate(&mut self) {
        let (a, b) = self.selection();
        let (first, last) = self.chosen_lines();
        if a != b && self.buf.position(a).0 == self.buf.position(b).0 {
            let part = self.buf.slice(a, b);
            self.replace_range(b, b, &part, b + part.len(), b);
            return;
        }
        let end = self.buf.line_start(last) + self.buf.line(last).len();
        let block = self.buf.slice(self.buf.line_start(first), end);
        let shift = block.len() + 1;
        let (caret, anchor) = (self.caret, self.anchor);
        self.replace_range(end, end, &format!("
{block}"), caret + shift, anchor + shift);
    }

    /// The chosen lines (the caret's when nothing is chosen): from the first's start to the start of
    /// the line after the last - or the end of the text, when the last is the last.
    fn lines_span(&self) -> (usize, usize) {
        let (first, last) = self.chosen_lines();
        let start = self.buf.line_start(first);
        let end = if last + 1 < self.buf.line_count() { self.buf.line_start(last + 1) } else { self.buf.len() };
        (start, end)
    }

    /// The chosen lines' text ending in a line break - what Ctrl+C or Ctrl+X take with nothing
    /// chosen, so a paste puts them back as whole lines, as Visual Studio does.
    pub fn lines_text(&self) -> String {
        let (start, end) = self.lines_span();
        let mut text = self.buf.slice(start, end);
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text
    }

    /// Ctrl+L: the chosen lines (or the caret's) taken out, their text given back for the
    /// clipboard ([`Model::lines_text`]); Ctrl+Shift+L is the same with the text let go. The caret
    /// goes to the start of the line that takes their place.
    pub fn cut_lines(&mut self) -> String {
        if self.buf.is_empty() {
            return String::new();
        }
        let text = self.lines_text();
        let (start, end) = self.lines_span();
        // The last line has no break after it: the break before it goes with it.
        let from = if end == self.buf.len() && start > 0 && !self.buf.slice(start, end).ends_with('\n') { start - 1 } else { start };
        self.replace_range(from, end, "", from, from);
        let line = self.buf.position(self.caret).0;
        self.caret = self.buf.line_start(line);
        self.anchor = self.caret;
        text
    }

    /// Ctrl+Enter (`above`) and Ctrl+Shift+Enter: a new line above or below the caret's, with its
    /// indent, the caret on it.
    pub fn open_line(&mut self, above: bool) {
        let (line, _) = self.buf.position(self.caret);
        let current = self.buf.line(line);
        let indent: String = current.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        if above {
            let at = self.buf.line_start(line);
            self.replace_range(at, at, &format!("{indent}\n"), at + indent.len(), at + indent.len());
        } else {
            let at = self.buf.line_start(line) + current.len();
            let caret = at + 1 + indent.len();
            self.replace_range(at, at, &format!("\n{indent}"), caret, caret);
        }
    }

    /// Ctrl+Shift+U (`upper`) and Ctrl+U: the chosen text in capitals or small letters, still
    /// chosen; with nothing chosen, the letter after the caret, and the caret past it.
    pub fn change_case(&mut self, upper: bool) {
        let (a, b) = self.selection();
        let (a, b, keep) = if a == b {
            let (line, col) = self.buf.position(a);
            match self.buf.line(line)[col..].chars().next() {
                Some(c) => (a, a + c.len_utf8(), false),
                None => return,
            }
        } else {
            (a, b, true)
        };
        let old = self.buf.slice(a, b);
        let new = if upper { old.to_uppercase() } else { old.to_lowercase() };
        let end = a + new.len();
        let (caret, anchor) = match (keep, self.caret >= self.anchor) {
            (false, _) => (end, end),
            (true, true) => (end, a),
            (true, false) => (a, end),
        };
        if new == old {
            self.caret = caret;
            self.anchor = anchor;
            return;
        }
        self.replace_range(a, b, &new, caret, anchor);
    }

    /// Ctrl+Backspace (`back`) and Ctrl+Delete: the word before or after the caret taken out, or
    /// what is chosen.
    pub fn delete_word(&mut self, back: bool) {
        if self.caret == self.anchor {
            self.move_caret(if back { Move::WordLeft } else { Move::WordRight }, true);
        }
        self.insert("");
    }

    /// Ctrl+] (and with Shift, choosing all the way): the caret to the bracket that matches the one
    /// beside it - after a closing one, before an opening one, so a second press goes back.
    pub fn go_to_brace(&mut self, select: bool) -> bool {
        // The pair, opening one first; which of them is beside the caret, as `matching_brace` looks:
        // after the caret first, then before it.
        let Some((open, close)) = matching_brace(&self.buf.text(), self.caret) else { return false };
        let c = self.caret;
        let at_close = close == c || (open != c && close + 1 == c);
        self.caret = if at_close { open } else { close + 1 };
        if !select {
            self.anchor = self.caret;
        }
        self.goal = None;
        true
    }

    /// Indents the selected lines one level (`out` false) or takes one level off them.
    pub fn indent_lines(&mut self, out: bool) {
        let (a, b) = self.selection();
        let (first, _) = self.buf.position(a);
        let (last, last_col) = self.buf.position(b);
        let last = if last > first && last_col == 0 { last - 1 } else { last };
        let start = self.buf.line_start(first);
        let end = self.buf.line_start(last) + self.buf.line(last).len();
        let text = self.buf.slice(start, end);
        let changed: Vec<String> = text
            .split('\n')
            .map(|l| {
                if out {
                    // A tab, or up to a level of spaces.
                    if let Some(rest) = l.strip_prefix('\t') {
                        return rest.to_string();
                    }
                    let n = l.chars().take(crate::prefs::get().tab_size).take_while(|c| *c == ' ').count();
                    l[n..].to_string()
                } else if l.is_empty() {
                    String::new()
                } else {
                    format!("{}{l}", crate::prefs::indent())
                }
            })
            .collect();
        let joined = changed.join("\n");
        self.anchor = start;
        self.caret = end;
        self.replace(&joined, false);
        self.anchor = start;
        self.caret = start + joined.len();
    }
}

/// The bracket beside the caret at `at` (after it first, then before it) and the one that
/// matches it, as byte offsets - brackets in strings, character literals and comments left out.
pub fn matching_brace(text: &str, at: usize) -> Option<(usize, usize)> {
    let b = text.as_bytes();
    let code = code_brackets(text);
    matching_in(b, &code, at)
}

/// The places that can fold: each `{` whose `}` is on a later line, as (its line, the `}`'s
/// line), by first line; of several on one line, the one reaching furthest.
pub fn fold_regions(text: &str) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let line_of = |at: usize| starts.partition_point(|s| *s <= at) - 1;
    let mut open: Vec<usize> = Vec::new();
    let mut out: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for p in code_brackets(text) {
        match b[p] {
            b'{' => open.push(p),
            b'}' => {
                if let Some(o) = open.pop() {
                    let (a, z) = (line_of(o), line_of(p));
                    if z > a {
                        let e = out.entry(a).or_insert(z);
                        *e = (*e).max(z);
                    }
                }
            }
            _ => {}
        }
    }
    out.into_iter().collect()
}

/// The offsets of the brackets that are code - not in strings, characters or comments - in order.
fn code_brackets(text: &str) -> Vec<usize> {
    let b = text.as_bytes();
    let mut code: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i += 2;
                continue;
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
            }
            // 'x' and '\n' are characters; 'a in a lifetime is not.
            b'\'' if b.get(i + 2) == Some(&b'\'') && b.get(i + 1) != Some(&b'\\') => i += 2,
            b'\'' if b.get(i + 1) == Some(&b'\\') => {
                i += 2;
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
            }
            b'(' | b')' | b'[' | b']' | b'{' | b'}' => code.push(i),
            _ => {}
        }
        i += 1;
    }
    code
}

fn matching_in(b: &[u8], code: &[usize], at: usize) -> Option<(usize, usize)> {
    let open = |c: u8| matches!(c, b'(' | b'[' | b'{');
    let pair = |c: u8| match c {
        b'(' => b')',
        b'[' => b']',
        b'{' => b'}',
        b')' => b'(',
        b']' => b'[',
        _ => b'{',
    };
    let k = code.iter().position(|&p| p == at).or_else(|| code.iter().position(|&p| p + 1 == at))?;
    let c = b[code[k]];
    let mut depth = 0i32;
    if open(c) {
        for &p in &code[k + 1..] {
            if b[p] == c {
                depth += 1;
            } else if b[p] == pair(c) {
                if depth == 0 {
                    return Some((code[k], p));
                }
                depth -= 1;
            }
        }
    } else {
        for &p in code[..k].iter().rev() {
            if b[p] == c {
                depth += 1;
            } else if b[p] == pair(c) {
                if depth == 0 {
                    return Some((p, code[k]));
                }
                depth -= 1;
            }
        }
    }
    None
}

/// Rust code snippets, as Visual Studio's: a short word, then Tab, and the code is there - `$0`
/// where the caret goes.
/// `${1:name}` is a field to fill in, Tab goes to the next; a field written twice changes in both.
pub const SNIPPETS: &[(&str, &str)] = &[
    ("fn", "fn ${1:name}($2) {\n    $0\n}"),
    ("pfn", "pub fn ${1:name}($2) {\n    $0\n}"),
    ("if", "if ${1:condition} {\n    $0\n}"),
    ("ifl", "if let Some(${1:x}) = ${2:value} {\n    $0\n}"),
    ("ife", "if ${1:condition} {\n    $0\n} else {\n}"),
    ("for", "for ${1:item} in ${2:items} {\n    $0\n}"),
    ("while", "while ${1:condition} {\n    $0\n}"),
    ("loop", "loop {\n    $0\n}"),
    ("match", "match ${1:value} {\n    ${2:_} => {$0}\n}"),
    ("struct", "struct ${1:Name} {\n    $0\n}"),
    ("enum", "enum ${1:Name} {\n    $0\n}"),
    ("impl", "impl ${1:Name} {\n    $0\n}"),
    ("test", "#[test]\nfn ${1:it_works}() {\n    $0\n}"),
    ("tests", "#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn ${1:it_works}() {\n        $0\n    }\n}"),
    ("main", "fn main() {\n    $0\n}"),
    ("pln", "println!(\"{}\", ${1:value});$0"),
    ("ok", "Ok($0)"),
    ("derive", "#[derive(Debug, Clone$0)]"),
    // Phai Studio's own: a window's everyday code.
    ("alert", "ui.alert(\"${1:Saved}\");$0"),
    ("confirm", "if ui.confirm(\"${1:Delete it?}\") {\n    $0\n}"),
    ("prompt", "if let Some(${1:name}) = ui.prompt(\"${2:Your name?}\", \"\") {\n    $0\n}"),
    ("msg", "ui.alert(\"${1:Saved}\");$0"),
    ("yesno", "if ui.confirm(\"${1:Delete it?}\") {\n    $0\n}"),
    ("bg", "let invoker = ui.invoker();\nstd::thread::spawn(move || {\n    let ${2:result} = ${3:work()};\n    ${1:MainWindow}Ui::begin_invoke(invoker, move |me: &mut ${1:MainWindow}, ui: &${1:MainWindow}Ui| {\n        $0\n    });\n});"),
    ("show", "crate::${2:other_form}_ui::${1:OtherForm}Ui::show(ui.hwnd, crate::${2:other_form}::${1:OtherForm}::default());$0"),
    ("dialog", "if crate::${2:other_form}_ui::${1:OtherForm}Ui::show_dialog(ui.hwnd, crate::${2:other_form}::${1:OtherForm}::default()) == DialogResult::Ok {\n    $0\n}"),
    ("status", "ui.${1:status}.set_part_text(0, &tf(\"${2:Ready}\", &[]));$0"),
    ("input", "if let Some(${1:name}) = ui.prompt(\"${2:Your name?}\", \"\") {\n    $0\n}"),
    ("openfile", "if let Some(${1:path}) = ui.open_file(\"${2:Text files|*.txt}\") {\n    $0\n}"),
    ("savefile", "if let Some(${1:path}) = ui.save_file(\"${2:Text files|*.txt}\", \"${3:notes.txt}\") {\n    $0\n}"),
    ("now", "now().format(\"${1:dd/MM/yyyy HH:mm}\")$0"),
];

/// The find bar's choices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindOpts {
    /// Upper and lower case kept apart.
    pub case: bool,
    /// Only where the words stand alone - no letter, digit or _ either side.
    pub word: bool,
    /// The query is a regular expression.
    pub regex: bool,
}

fn regex_of(query: &str, o: FindOpts) -> Option<regex::Regex> {
    let pattern = if o.regex { query.to_string() } else { regex::escape(query) };
    let pattern = if o.word { format!(r"\b(?:{pattern})\b") } else { pattern };
    regex::RegexBuilder::new(&pattern).case_insensitive(!o.case).build().ok()
}

/// Every match of `query` in `text` with these choices; a regular expression that does not read
/// matches nothing.
pub fn find_matches(text: &str, query: &str, o: FindOpts) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return vec![];
    }
    if !o.regex && !o.word {
        return find_all(text, query, o.case);
    }
    match regex_of(query, o) {
        Some(re) => re.find_iter(text).filter(|m| m.end() > m.start()).map(|m| (m.start(), m.end())).collect(),
        None => vec![],
    }
}

/// Every place `query` is in `text`, as byte ranges; `case` false finds it in any case.
pub fn find_all(text: &str, query: &str, case: bool) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return vec![];
    }
    if !case {
        // Lower case the same length as the text (ASCII, Thai, most): offsets carry over, and the
        // plain search is quick.
        let (lt, lq) = (text.to_lowercase(), query.to_lowercase());
        if lt.len() == text.len() && lt.char_indices().map(|(i, _)| i).eq(text.char_indices().map(|(i, _)| i)) {
            return find_all(&lt, &lq, true).into_iter().filter(|(a, b)| text.is_char_boundary(*a) && text.is_char_boundary(*b)).collect();
        }
    }
    let mut out = Vec::new();
    if case {
        let mut from = 0;
        while let Some(i) = text[from..].find(query) {
            out.push((from + i, from + i + query.len()));
            from += i + query.len().max(1);
        }
    } else {
        // Compare character by character, so offsets stay those of the text itself.
        let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let mut k = 0;
        while k < chars.len() {
            let mut j = k;
            let mut m = 0;
            let mut low = Vec::new();
            while j < chars.len() && low.len() < q.len() {
                low.extend(chars[j].1.to_lowercase());
                j += 1;
            }
            while m < q.len() && m < low.len() && low[m] == q[m] {
                m += 1;
            }
            if m == q.len() && low.len() == q.len() {
                let end = chars.get(j).map(|c| c.0).unwrap_or(text.len());
                out.push((chars[k].0, end));
                k = j;
            } else {
                k += 1;
            }
        }
    }
    out
}

impl Model {
    /// Chooses the next place `query` is after the caret (or before it, `forward` false),
    /// going round the end. False when it is nowhere.
    pub fn find(&mut self, query: &str, case: bool, forward: bool) -> bool {
        self.find_with(query, FindOpts { case, ..Default::default() }, forward)
    }

    /// Find with the find bar's choices: case, whole word, regular expression.
    pub fn find_with(&mut self, query: &str, o: FindOpts, forward: bool) -> bool {
        let text = self.buf.text();
        let hits = find_matches(&text, query, o);
        if hits.is_empty() {
            return false;
        }
        let (a, b) = self.selection();
        let hit = if forward { hits.iter().find(|h| h.0 >= b).or(hits.first()) } else { hits.iter().rev().find(|h| h.1 <= a).or(hits.last()) };
        let &(s, e) = hit.unwrap();
        self.anchor = s;
        self.caret = e;
        true
    }

    /// Replaces the chosen text if it is `query`, then finds the next.
    pub fn replace_one(&mut self, query: &str, with: &str, case: bool) -> bool {
        self.replace_one_with(query, with, FindOpts { case, ..Default::default() })
    }

    /// Replace with the find bar's choices; a regular expression's `$1` takes what its group found.
    pub fn replace_one_with(&mut self, query: &str, with: &str, o: FindOpts) -> bool {
        let (a, b) = self.selection();
        let text = self.buf.text();
        // The chosen words are one of the matches: replaced.
        if a != b && find_matches(&text, query, o).contains(&(a, b)) {
            let new = if o.regex { regex_of(query, o).map(|re| re.replace(&text[a..b], with).to_string()).unwrap_or_else(|| with.to_string()) } else { with.to_string() };
            self.insert(&new);
        }
        self.find_with(query, o, true)
    }

    /// Replaces every `query` with `with` in one undo step; returns how many.
    pub fn replace_all(&mut self, query: &str, with: &str, case: bool) -> usize {
        self.replace_all_with(query, with, FindOpts { case, ..Default::default() })
    }

    pub fn replace_all_with(&mut self, query: &str, with: &str, o: FindOpts) -> usize {
        let text = self.buf.text();
        let hits = find_matches(&text, query, o);
        if hits.is_empty() {
            return 0;
        }
        let re = if o.regex { regex_of(query, o) } else { None };
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for (s, e) in &hits {
            out.push_str(&text[at..*s]);
            match &re {
                Some(re) => out.push_str(&re.replace(&text[*s..*e], with)),
                None => out.push_str(with),
            }
            at = *e;
        }
        out.push_str(&text[at..]);
        self.anchor = 0;
        self.caret = self.buf.len();
        self.insert(&out);
        self.caret = 0;
        self.anchor = 0;
        hits.len()
    }
}

/// The end of a comment that has one: a PHS page's `<?# ... ?>`, HTML's `<!-- ... -->`.
fn comment_close(mark: &str) -> &'static str {
    match mark {
        "<?#" => "?>",
        "<!--" => "-->",
        "/*" => "*/",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, caret: usize, anchor: usize) -> Model {
        let mut m = Model::new(text);
        m.caret = caret;
        m.anchor = anchor;
        m
    }

    #[test]
    fn comment_and_uncomment_apart() {
        let mut m = at("a\n// b\n", 0, 7);
        m.set_comment("//", true);
        assert_eq!(m.buf.text(), "// a\n// // b\n");
        m.set_comment("//", false);
        assert_eq!(m.buf.text(), "a\n// b\n");
        m.set_comment("//", false);
        assert_eq!(m.buf.text(), "a\nb\n");
        // Nothing commented: nothing to take off, nothing to undo.
        m.set_comment("//", false);
        assert_eq!(m.buf.text(), "a\nb\n");
        m.undo();
        assert_eq!(m.buf.text(), "a\n// b\n");
    }

    #[test]
    fn lines_cut_and_deleted() {
        let mut m = at("one\ntwo\nthree", 5, 5);
        assert_eq!(m.cut_lines(), "two\n");
        assert_eq!(m.buf.text(), "one\nthree");
        assert_eq!(m.caret, 4);
        // The last line: its break before it goes, the text comes with one.
        assert_eq!(m.cut_lines(), "three\n");
        assert_eq!(m.buf.text(), "one");
        assert_eq!(m.caret, 0);
        m.undo();
        assert_eq!(m.buf.text(), "one\nthree");
        // Two lines chosen.
        let mut m = at("a\nb\nc\n", 0, 3);
        assert_eq!(m.cut_lines(), "a\nb\n");
        assert_eq!(m.buf.text(), "c\n");
        assert_eq!(at("x\ny", 3, 3).lines_text(), "y\n");
        assert_eq!(Model::new("").cut_lines(), "");
    }

    #[test]
    fn a_line_opened_above_and_below() {
        let mut m = at("fn a() {\n    let x = 1;\n}", 15, 15);
        m.open_line(true);
        assert_eq!(m.buf.text(), "fn a() {\n    \n    let x = 1;\n}");
        assert_eq!(m.caret, 13);
        let mut m = at("fn a() {\n    let x = 1;\n}", 15, 15);
        m.open_line(false);
        assert_eq!(m.buf.text(), "fn a() {\n    let x = 1;\n    \n}");
        assert_eq!(m.caret, 28);
    }

    #[test]
    fn case_changed() {
        let mut m = at("let Name = 1;", 4, 8);
        m.change_case(true);
        assert_eq!(m.buf.text(), "let NAME = 1;");
        assert_eq!(m.selection(), (4, 8));
        m.change_case(false);
        assert_eq!(m.buf.text(), "let name = 1;");
        // Nothing chosen: the letter after the caret, then on past it.
        let mut m = at("abc", 0, 0);
        m.change_case(true);
        m.change_case(true);
        assert_eq!(m.buf.text(), "ABc");
        assert_eq!(m.caret, 2);
        // Thai has no capitals: unchanged, nothing to undo.
        let mut m = at("ไทย", 0, 9);
        m.change_case(true);
        assert_eq!(m.buf.text(), "ไทย");
        assert!(!m.can_undo());
    }

    #[test]
    fn words_deleted_and_braces_matched() {
        let mut m = at("let value = 1;", 9, 9);
        m.delete_word(true);
        assert_eq!(m.buf.text(), "let  = 1;");
        let mut m = at("fn a() { b(); }", 7, 7);
        assert!(m.go_to_brace(false));
        assert_eq!(m.caret, 15);
        assert!(m.go_to_brace(false));
        assert_eq!(m.caret, 7);
        assert!(m.go_to_brace(true));
        assert_eq!(m.selection(), (7, 15));
        assert!(!at("none", 1, 1).go_to_brace(false));
    }

    fn at_end(text: &str) -> Model {
        let mut m = Model::new(text);
        m.caret = text.len();
        m.anchor = m.caret;
        m
    }

    #[test]
    fn several_carets_type_together() {
        let mut m = Model::new("let a = 1;\nlet b = 2;\nlet c = 3;");
        // A box from "a" to "c": one caret on each line, before the letter.
        m.box_select((0, 4), (2, 4));
        assert_eq!(m.carets().len(), 3);
        m.type_all("my_");
        assert_eq!(m.buf.text(), "let my_a = 1;\nlet my_b = 2;\nlet my_c = 3;");
        m.backspace_all();
        assert_eq!(m.buf.text(), "let mya = 1;\nlet myb = 2;\nlet myc = 3;");
        m.undo();
        assert_eq!(m.buf.text(), "let my_a = 1;\nlet my_b = 2;\nlet my_c = 3;", "one undo step for all");
        // Shift+Alt+.: the next "let" chosen too, then typed over.
        let mut m = Model::new("let x;\nlet y;");
        m.anchor = 0;
        m.caret = 3;
        assert!(m.add_next_match());
        m.type_all("var");
        assert_eq!(m.buf.text(), "var x;\nvar y;");
        m.delete_all();
        assert_eq!(m.buf.text(), "varx;\nvary;");
    }

    #[test]
    fn blocks_over_several_lines_can_fold() {
        let t = "fn a() {\n    if x { y }\n    if z {\n        w\n    }\n}\nfn b() {}\n";
        assert_eq!(fold_regions(t), vec![(0, 5), (2, 4)], "a one-line block does not fold");
    }

    #[test]
    fn brackets_match_past_strings_and_comments() {
        let t = "fn f(a: [u8; 2]) { let s = \"(}\"; // )\n g('(', a[0]) }";
        let open = t.find('{').unwrap();
        assert_eq!(matching_brace(t, open), Some((open, t.len() - 1)), "the string's and the comment's brackets are passed over");
        assert_eq!(matching_brace(t, t.len()), Some((open, t.len() - 1)), "the caret just after a bracket");
        let call = t.find("g(").unwrap() + 1;
        assert_eq!(matching_brace(t, call).map(|(_, b)| &t[b..]), Some(") }"), "'(' is a character");
        assert_eq!(matching_brace(t, 1), None, "no bracket beside the caret");
        assert_eq!(matching_brace("a[0", 1), None, "none to match");
    }

    #[test]
    fn a_whole_new_text_is_one_undo_step_and_keeps_the_caret() {
        let mut m = Model::new("fn main(){\nlet  x=1;\n}");
        m.caret = 21; // before the last brace
        m.anchor = 21;
        assert!(m.replace_whole("fn main() {\n    let x = 1;\n}"));
        assert_eq!(m.buf.text(), "fn main() {\n    let x = 1;\n}");
        assert_eq!(&m.buf.text()[m.caret..], "}", "still before the brace");
        assert!(!m.replace_whole("fn main() {\n    let x = 1;\n}"), "nothing to change");
        m.undo();
        assert_eq!(m.buf.text(), "fn main(){\nlet  x=1;\n}");
    }

    #[test]
    fn alt_arrows_move_lines_and_ctrl_d_doubles_them() {
        let mut m = Model::new("a
bb
ccc");
        m.caret = 3; // in "bb"
        m.anchor = 3;
        assert!(m.move_lines(true));
        assert_eq!(m.buf.text(), "bb
a
ccc");
        assert_eq!(m.caret, 1, "the caret went up with its line");
        assert!(!m.move_lines(true), "the top line goes no higher");
        assert!(m.move_lines(false) && m.move_lines(false));
        assert_eq!(m.buf.text(), "a
ccc
bb");
        assert!(!m.move_lines(false));
        m.undo();
        assert_eq!(m.buf.text(), "a
bb
ccc");
        assert_eq!(m.caret, 3, "undo puts the caret back where it was before that move");
        // Two lines chosen move together.
        let mut m = Model::new("1
2
3
4");
        m.anchor = 2;
        m.caret = 6; // the start of "4": that line is not chosen
        assert!(m.move_lines(true));
        assert_eq!(m.buf.text(), "2
3
1
4");
        assert_eq!(m.selected_text(), "2
3
");
        // Ctrl+D: a line, then a part of one.
        let mut m = Model::new("let x = 1;
end");
        m.caret = 4;
        m.anchor = 4;
        m.duplicate();
        assert_eq!(m.buf.text(), "let x = 1;
let x = 1;
end");
        assert_eq!(m.caret, 15, "the caret is on the copy");
        m.anchor = 15;
        m.caret = 16;
        m.duplicate();
        assert_eq!(m.buf.text(), "let x = 1;
let xx = 1;
end");
        assert_eq!(m.selected_text(), "x");
    }

    #[test]
    fn the_caret_steps_over_thai_marks_as_one_character() {
        let s = "สวัสดี";
        let stops: Vec<usize> = std::iter::successors(Some(0), |&i| (i < s.len()).then(|| next_stop(s, i))).collect();
        // ส ว ั ส ด ี  -> stops before ส, ว, ส, ด and at the end: ั and ี join the letter before.
        assert_eq!(stops.len(), 5, "{stops:?}");
        assert_eq!(prev_stop(s, s.len()), "สวัส".len());
        let mut m = at_end("กี่");
        m.backspace();
        assert_eq!(m.buf.text(), "", "ก with its vowel and tone goes as one");
    }

    #[test]
    fn typing_keeps_the_indent_and_one_undo_takes_back_a_word() {
        let mut m = at_end("fn main() {");
        m.type_text("\n");
        assert_eq!(m.buf.text(), "fn main() {\n    ");
        for c in "hello".chars() {
            m.type_text(&c.to_string());
        }
        m.type_text("\n");
        m.type_text("}");
        assert_eq!(m.buf.text(), "fn main() {\n    hello\n}");
        m.undo();
        m.undo();
        assert_eq!(m.buf.text(), "fn main() {\n    hello", "the closing brace and the new line came back separately");
        m.undo();
        assert_eq!(m.buf.text(), "fn main() {\n    ", "hello went at once");
        m.redo();
        assert_eq!(m.buf.text(), "fn main() {\n    hello");
    }

    #[test]
    fn a_new_line_in_front_of_code_does_not_indent_it() {
        let mut m = Model::new("fn main() {");
        m.type_text("
");
        assert_eq!(m.buf.text(), "
fn main() {", "broken at the start, the brace was not before the caret");
        let mut m = Model::new("    let x = 1;");
        m.caret = 2;
        m.anchor = 2;
        m.type_text("
");
        assert_eq!(m.buf.text(), "  
    let x = 1;", "broken inside the indent, the code keeps its whole indent");
    }

    #[test]
    fn moves_by_word_line_and_page_keep_their_column() {
        let mut m = Model::new("let value = 42;\nx\nlet other = 7;");
        m.move_caret(Move::WordRight, false);
        assert_eq!(m.caret, 4);
        m.move_caret(Move::WordRight, true);
        assert_eq!(m.selected_text(), "value ");
        m.move_caret(Move::End, false);
        m.move_caret(Move::Down, false);
        assert_eq!(m.buf.position(m.caret), (1, 1), "a short line holds the caret at its end");
        m.move_caret(Move::Down, false);
        assert_eq!(m.buf.position(m.caret), (2, 14), "and the next long one gives the column back");
        m.move_caret(Move::Home, false);
        assert_eq!(m.buf.position(m.caret), (2, 0));
    }

    #[test]
    fn backspace_takes_indent_a_level_at_a_time_and_selections_go_whole() {
        let mut m = at_end("        ");
        m.backspace();
        assert_eq!(m.buf.text(), "    ");
        let mut m = Model::new("abc def");
        m.anchor = 1;
        m.caret = 5;
        m.backspace();
        assert_eq!(m.buf.text(), "aef");
    }

    #[test]
    fn lines_indent_and_unindent_together() {
        let mut m = Model::new("a\nb\nc");
        m.select_all();
        m.indent_lines(false);
        assert_eq!(m.buf.text(), "    a\n    b\n    c");
        m.indent_lines(true);
        assert_eq!(m.buf.text(), "a\nb\nc");
    }

    #[test]
    fn find_goes_round_and_ignores_case_when_asked() {
        assert_eq!(find_all("Ab ab AB", "ab", false).len(), 3);
        assert_eq!(find_all("Ab ab AB", "ab", true), vec![(3, 5)]);
        assert_eq!(find_all("ไทย ไทย", "ไทย", true).len(), 2);
        let mut m = Model::new("one two one");
        assert!(m.find("one", true, true));
        assert_eq!(m.selection(), (0, 3));
        assert!(m.find("one", true, true));
        assert_eq!(m.selection(), (8, 11));
        assert!(m.find("one", true, true), "and round again");
        assert_eq!(m.selection(), (0, 3));
        assert!(!m.find("three", true, true));
    }

    #[test]
    fn a_snippet_word_and_tab_make_its_code() {
        let mut m = Model::new("fn main() {\n    for\n}");
        m.caret = "fn main() {\n    for".len();
        m.anchor = m.caret;
        assert!(m.expand_snippet());
        assert_eq!(m.buf.text(), "fn main() {\n    for item in items {\n        \n    }\n}", "at the line's indent");
        assert_eq!(m.selected_text(), "item", "its first field chosen");
        m.undo();
        assert_eq!(m.buf.text(), "fn main() {\n    for\n}", "one undo step");
        let mut m = Model::new("x.fn");
        m.caret = 4;
        m.anchor = 4;
        assert!(!m.expand_snippet(), "a method name is not a snippet");
    }

    #[test]
    fn a_snippets_fields_are_filled_in_with_tab_and_a_field_twice_changes_twice() {
        assert_eq!(parse_snippet("a ${1:x} b $2 ${1:x} $0!"), ("a x b  x !".to_string(), vec![(1, 2, 3), (2, 6, 6), (1, 7, 8)], Some(9)));
        assert_eq!(parse_snippet("cost $5 and ${x}"), ("cost  and ${x}".to_string(), vec![(5, 5, 5)], None));
        let mut m = Model::new("bg");
        m.caret = 2;
        m.anchor = 2;
        assert!(m.expand_snippet());
        assert_eq!(m.selected_text(), "MainWindow", "field 1 first, where it is first written");
        m.type_text("Shop");
        assert!(m.next_snippet_field());
        assert_eq!(m.selected_text(), "result");
        assert_eq!(m.buf.text().matches("Shop").count(), 3, "every place of field 1: {}", m.buf.text());
        assert!(!m.buf.text().contains("MainWindow"));
        m.type_text("rows");
        assert!(m.next_snippet_field());
        assert_eq!(m.selected_text(), "work()");
        m.type_text("load()");
        assert!(m.next_snippet_field(), "the last field: the caret goes to $0");
        assert!(m.snippet.is_none());
        let t = m.buf.text();
        assert!(t.contains("let rows = load();"), "{t}");
        assert!(t.contains("ShopUi::begin_invoke(invoker, move |me: &mut Shop, ui: &ShopUi| {"), "{t}");
        assert_eq!(&t[m.caret..m.caret + 1], "\n", "the caret inside the closure: {t}");
        // The caret gone elsewhere: Tab is Tab again.
        let mut m = Model::new("fn main() {\n    if\n}");
        m.caret = "fn main() {\n    if".len();
        m.anchor = m.caret;
        assert!(m.expand_snippet());
        m.caret = 0;
        m.anchor = 0;
        assert!(!m.next_snippet_field());
        // A Phai snippet in a file without the prelude: its line put in at the top, the snippet
        // filled in where it was typed.
        let mut m = Model::new("//! x\nuse crate::a;\n\nfn f() {\n    now\n}");
        m.caret = m.buf.text().find("now").unwrap() + 3;
        m.anchor = m.caret;
        assert!(m.expand_snippet());
        assert_eq!(m.selected_text(), "dd/MM/yyyy HH:mm");
        let t = m.buf.text();
        assert!(t.starts_with("//! x\nuse phai_ui::prelude::*;\nuse crate::a;\n"), "{t}");
        assert!(t.contains("    now().format(\"dd/MM/yyyy HH:mm\")"), "{t}");
        // A snippet of the person's own, in place of a built-in.
        set_user_snippets(vec![("pln".into(), "eprintln!(\"${1:x}\");".into())]);
        let mut m = Model::new("pln");
        m.caret = 3;
        m.anchor = 3;
        assert!(m.expand_snippet());
        assert_eq!(m.buf.text(), "eprintln!(\"x\");");
        set_user_snippets(vec![]);
    }

    #[test]
    fn brackets_and_quotes_come_in_pairs() {
        let typed = |start: &str, keys: &str| {
            let mut m = Model::new(start);
            m.caret = start.len();
            m.anchor = m.caret;
            for c in keys.chars() {
                if !m.type_paired(c) {
                    m.type_text(&c.to_string());
                }
            }
            let t = m.buf.text();
            format!("{}|{}", &t[..m.caret], &t[m.caret..])
        };
        assert_eq!(typed("    ui.msg", "("), "    ui.msg(|)");
        assert_eq!(typed("    ui.msg", "(\""), "    ui.msg(\"|\")");
        assert_eq!(typed("    ui.msg", "(\"Hi\")"), "    ui.msg(\"Hi\")|", "typed over the closers");
        assert_eq!(typed("    ui.msg", "(\"Hi\");"), "    ui.msg(\"Hi\");|");
        assert_eq!(typed("    let v = vec!", "[1, 2]"), "    let v = vec![1, 2]|");
        assert_eq!(typed("    // a note ", "("), "    // a note (|", "not in a comment");
        assert_eq!(typed("    let s = \"a ", "("), "    let s = \"a (|", "not in a string");
        assert_eq!(typed("    let s = word", "\""), "    let s = word\"|", "not after a word");
        // Before a word: as it is.
        let mut m = Model::new("ab");
        assert!(!m.type_paired('('));
        // A selection wrapped.
        let mut m = Model::new("x = name;");
        m.anchor = 4;
        m.caret = 8;
        assert!(m.type_paired('"'));
        assert_eq!(m.buf.text(), "x = \"name\";");
        assert_eq!(m.selected_text(), "name");
        // Backspace in an empty pair takes both.
        let mut m = Model::new("f()");
        m.caret = 2;
        m.anchor = 2;
        assert!(m.backspace_pair());
        assert_eq!(m.buf.text(), "f");
        let mut m = Model::new("f(a)");
        m.caret = 3;
        m.anchor = 3;
        assert!(!m.backspace_pair());
        assert_eq!(unescaped_quotes(r#"let s = "a\"b"#), 1);
        // Enter between braces just typed: the closer under the opener, the caret between.
        let mut m = Model::new("    fn f() ");
        m.caret = m.buf.len();
        m.anchor = m.caret;
        assert!(m.type_paired('{'));
        m.type_text("\n");
        let t = m.buf.text();
        assert_eq!(t, "    fn f() {\n        \n    }");
        assert_eq!(&t[..m.caret], "    fn f() {\n        ");
    }

    #[test]
    fn ui_colon_colon_is_ui_dot() {
        let at_end = |t: &str| {
            let mut m = Model::new(t);
            m.caret = t.len();
            m.anchor = m.caret;
            m.colon_after_variable()
        };
        assert!(at_end("        ui:"));
        assert!(at_end("    let x = e:"));
        assert!(at_end("(ui:"));
        assert!(!at_end("        phai_ui:"), "a path's own name");
        assert!(!at_end("        gui:"));
        assert!(!at_end("        ui"), "no colon yet");
        assert!(!at_end("    // ui:"), "in a comment");
        assert!(!at_end("    let s = \"ui:"), "in a string");
        assert!(!at_end("    crate::ui:"), "a module's");
    }

    #[test]
    fn a_types_dot_is_rusts_colons() {
        let at_end = |t: &str| {
            let mut m = Model::new(t);
            m.caret = t.len();
            m.anchor = m.caret;
            m.dot_after_type()
        };
        assert!(at_end("    ui.alert(\"ok\", MessageBoxButtons"));
        assert!(at_end("    let c = Color"));
        assert!(at_end("DialogResult"));
        assert!(!at_end("    ui"), "a variable");
        assert!(!at_end("    MAX"), "a constant");
        assert!(!at_end("    self.Name"), "a field, though oddly named");
        assert!(!at_end("    Self"), "Self.x is no Rust, Self:: is typed as it is");
        assert!(!at_end("    // see Color"), "in a comment");
        assert!(!at_end("    let s = \"Color"), "in a string");
        assert!(!at_end("    let x = 1"), "a number");
    }

    #[test]
    fn the_next_argument_of_a_call_is_known() {
        let at_end = |t: &str| {
            let mut m = Model::new(t);
            m.caret = t.len();
            m.anchor = m.caret;
            m.at_argument()
        };
        assert!(at_end("    ui.message_box(\"ok\","));
        assert!(at_end("    ui.message_box(\"ok\", "), "a space after the comma too");
        assert!(at_end("    ui.message_box("));
        assert!(at_end("    ui.message_box(\"a, b\", "), "a comma in a string is not the call's");
        assert!(at_end("    f(g(1), "), "the inner call closed");
        assert!(at_end("    foo(\n        1, "), "the call over lines");
        assert!(at_end("    v.push::<u8>("));
        assert!(!at_end("    ui.message_box(\"ok\",  "), "two spaces: the person is laying it out");
        assert!(!at_end("    ui.message_box(\"ok\", x"), "a word begun: the list comes as it is typed");
        assert!(!at_end("    let s = \"a, "), "in a string");
        assert!(!at_end("    // f(a, "), "in a comment");
        assert!(!at_end("    let v = [1, "), "an array");
        assert!(!at_end("    let (a, "), "a tuple");
        assert!(!at_end("    fn add(a: i32, "), "a function's own parameters");
        assert!(!at_end("    pub fn add("));
        assert!(!at_end("    if ("));
        assert!(!at_end("    let t = (1, "), "a tuple's value");
        assert!(!at_end("    Point { x: 1, "), "a struct's fields");
    }

    #[test]
    fn whole_words_and_regular_expressions() {
        let o = |case, word, regex| FindOpts { case, word, regex };
        assert_eq!(find_matches("sum summary sum_x Sum", "sum", o(false, true, false)), vec![(0, 3), (18, 21)], "alone only, any case");
        assert_eq!(find_matches("a1 b22 c333", r"[a-z]\d{2,}", o(true, false, true)), vec![(3, 6), (7, 11)]);
        assert!(find_matches("x", "(", o(false, false, true)).is_empty(), "a broken expression finds nothing");
        let mut m = Model::new("let a1 = b2;");
        assert_eq!(m.replace_all_with(r"([a-z])(\d)", "$2$1", o(true, false, true)), 2);
        assert_eq!(m.buf.text(), "let 1a = 2b;", "groups taken into the replacement");
    }

    #[test]
    fn replace_one_and_all_with_one_undo() {
        let mut m = Model::new("let a = a + a;");
        assert_eq!(m.replace_all("a", "b", true), 3);
        assert_eq!(m.buf.text(), "let b = b + b;");
        m.undo();
        assert_eq!(m.buf.text(), "let a = a + a;", "all of it back at once");
        let mut m = Model::new("x x");
        m.find("x", true, true);
        m.replace_one("x", "yy", true);
        assert_eq!(m.buf.text(), "yy x");
        assert_eq!(m.selected_text(), "x", "and the next one chosen");
    }

    #[test]
    fn double_click_takes_the_word() {
        let mut m = Model::new("call some_fn(now)");
        m.select_word(7);
        assert_eq!(m.selected_text(), "some_fn");
    }

    #[test]
    fn many_edits_are_one_undo_step_and_the_caret_keeps_its_place() {
        let mut m = Model::new("go(); go(); go();");
        m.caret = 7; // in the second `go`
        m.anchor = 7;
        m.edit_many(&[(12, 14, "run"), (0, 2, "run"), (6, 8, "run")]);
        assert_eq!(m.buf.text(), "run(); run(); run();");
        assert_eq!(m.caret, 8);
        m.undo();
        assert_eq!(m.buf.text(), "go(); go(); go();");
    }

    #[test]
    fn ctrl_slash_comments_and_uncomments_lines() {
        let mut m = Model::new("fn a() {\n    let x = 1;\n\n    go();\n}\n");
        m.anchor = m.buf.line_start(1);
        m.caret = m.buf.line_start(4);
        m.toggle_comment("//");
        assert_eq!(m.buf.text(), "fn a() {\n    // let x = 1;\n\n    // go();\n}\n");
        assert_eq!(m.selected_text(), "    // let x = 1;\n\n    // go();");
        m.toggle_comment("//");
        assert_eq!(m.buf.text(), "fn a() {\n    let x = 1;\n\n    go();\n}\n");
        // One line, the caret anywhere in it; one undo step back.
        let mut m = Model::new("x();\n");
        m.caret = 2;
        m.anchor = 2;
        m.toggle_comment("//");
        assert_eq!(m.buf.text(), "// x();\n");
        m.undo();
        assert_eq!(m.buf.text(), "x();\n");
        // A PHS page: each line wrapped as <?# ... ?>, and back.
        let mut m = Model::new("<ul>\n  <li><?= a ?></li>\n</ul>\n");
        m.anchor = 0;
        m.caret = m.buf.line_start(2);
        m.toggle_comment("<?#");
        assert_eq!(m.buf.text(), "<?# <ul> ?>\n<?#   <li><?= a ?></li> ?>\n</ul>\n");
        m.toggle_comment("<?#");
        assert_eq!(m.buf.text(), "<ul>\n  <li><?= a ?></li>\n</ul>\n");
    }
}
