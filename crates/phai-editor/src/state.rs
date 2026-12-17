#![cfg_attr(not(windows), allow(dead_code))] // the Windows editor's parts the drawn one does not use yet (wrap, marks, tests, ghosts)
//! What the code editor decides, the same on every system: the text and its caret (the [`Model`]), the rows
//! shown (folds, wrapping), each line's colours and comment state, the find bar's places, the grey suggestion,
//! the margin's marks. Windows' view (view.rs) and Linux's (view_os.rs) keep a [`Core`] and only draw it and
//! hear the keys and the pointer their own way: one editor, measured by the system's own letters.

use crate::model::{Model, Move};
use crate::syntax::{line_tokens, Language};

/// A suggestion shown grey after the caret, as an AI completion is: what Tab would put in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Ghost {
    /// Where it goes in: the caret when it was shown (a byte offset).
    pub(crate) at: usize,
    /// The text Tab puts in at `at`.
    pub(crate) text: String,
    /// Up to where what is there now is replaced (`at` itself when nothing is) - on the caret's line.
    pub(crate) to: usize,
    /// UTF-16 units of the suggestion already taken by Ctrl+Right.
    pub(crate) taken: usize,
}

/// How a line differs from the file as git last had it: the bar in the margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Added,
    Modified,
    /// Lines taken out just below this one.
    Removed,
    /// A line that is not in the other file (Compare Files' left side).
    Deleted,
}

/// The tests in `text`: each `fn` with `#[test]` above it (attributes between allowed) - its
/// line from 0 and its name.
pub fn tests_in(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        let rest = t.strip_prefix("pub ").unwrap_or(t);
        let rest = rest.strip_prefix("async ").unwrap_or(rest);
        let Some(after) = rest.strip_prefix("fn ") else { continue };
        let name: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let mut j = i;
        let mut is_test = false;
        while j > 0 {
            j -= 1;
            let a = lines[j].trim();
            if a.starts_with("#[") {
                if a.starts_with("#[test]") || a.starts_with("#[tokio::test") {
                    is_test = true;
                }
            } else if !a.starts_with("//") {
                break;
            }
        }
        if is_test && !name.is_empty() {
            out.push((i, name));
        }
    }
    out
}

/// What View shows besides the text: spaces and tabs as dots and arrows, a line at each indent
/// level, a line at a column (0 none) - as Visual Studio's View White Space, indent guides and
/// column guide.
pub fn set_view_options(white_space: bool, indent_guides: bool, column: usize) {
    WHITE_SPACE.store(white_space, std::sync::atomic::Ordering::Relaxed);
    INDENT_GUIDES.store(indent_guides, std::sync::atomic::Ordering::Relaxed);
    COLUMN_GUIDE.store(column, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) static WORD_WRAP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Word Wrap: long lines go on onto the rows below rather than past the window's edge.
pub fn set_word_wrap(on: bool) {
    WORD_WRAP.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Where each row begins, from each character's byte offset, the character, and where it ends
/// across the line (pixels or columns): no row wider than `max`, broken after the last space that
/// fits, else where it runs out.
pub fn wrap_by(ends: &[(usize, char, i32)], max: i32) -> Vec<usize> {
    let mut out = vec![0];
    let mut row_x = 0;
    let mut row_start = 0usize;
    let mut last_space: Option<(usize, i32)> = None;
    for (k, &(i, c, end)) in ends.iter().enumerate() {
        if end - row_x > max && i > row_start {
            let (at, x) = match last_space {
                Some((sp, x)) if sp > row_start => (sp, x),
                _ => (i, if k > 0 { ends[k - 1].2 } else { 0 }),
            };
            out.push(at);
            row_start = at;
            row_x = x;
            last_space = None;
        }
        if c == ' ' {
            if let Some(&(j, _, _)) = ends.get(k + 1) {
                last_space = Some((j, end));
            }
        }
    }
    out
}

/// Where each row of `s` begins when no row holds more than `cols` columns (a tab to its stop, a
/// Thai mark on the letter before it) - for a test; the editor measures with its font.
pub fn wrap_points(s: &str, cols: usize, tab: usize) -> Vec<usize> {
    let mut col = 0i32;
    let ends: Vec<(usize, char, i32)> = s
        .char_indices()
        .map(|(i, c)| {
            if !crate::model::joins_previous(c) {
                col += if c == '\t' { tab.max(1) as i32 - col % tab.max(1) as i32 } else { 1 };
            }
            (i, c, col)
        })
        .collect();
    wrap_by(&ends, cols as i32)
}

pub(crate) static BRACKET_COLOURS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub(crate) static STICKY_SCROLL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub(crate) static SCROLL_MAP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Bracket pair colours, sticky scroll and the scroll bar map, as Visual Studio's options have them.
pub fn set_view_extras(bracket_colours: bool, sticky_scroll: bool, scroll_map: bool) {
    BRACKET_COLOURS.store(bracket_colours, std::sync::atomic::Ordering::Relaxed);
    STICKY_SCROLL.store(sticky_scroll, std::sync::atomic::Ordering::Relaxed);
    SCROLL_MAP.store(scroll_map, std::sync::atomic::Ordering::Relaxed);
}

/// The scroll bar map's width, design pixels.
pub(crate) const MAP_W: i32 = 10;

pub(crate) static WHITE_SPACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(crate) static INDENT_GUIDES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub(crate) static COLUMN_GUIDE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The suggestion an inline completion makes at the caret of `m`, if it fits there.
pub(crate) fn ghost_of(m: &Model, start: (u32, u32), end: (u32, u32), text: &str) -> Option<Ghost> {
    let at = |(line, ch): (u32, u32)| {
        let l = line as usize;
        (l < m.buf.line_count()).then(|| m.buf.line_start(l) + crate::lsp::from_lsp(&m.buf.line(l), ch))
    };
    let (a, z) = (at(start)?, at(end)?);
    let caret = m.caret;
    let (line, _) = m.buf.position(caret);
    let all = m.buf.text();
    let line_end = m.buf.line_start(line) + m.buf.line(line).len();
    if a > caret || z > line_end || m.buf.position(a).0 != line {
        return None;
    }
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix(&all[a..caret])?;
    let to = z.max(caret);
    // What it would put in is what is there already: nothing to show.
    if rest.is_empty() || rest == &all[caret..to] {
        return None;
    }
    Some(Ghost { at: caret, text: rest.to_string(), to, taken: 0 })
}

/// Where Ctrl+Right ends in a suggestion: past its next word (or the spaces before it, or the
/// end of its line) - a byte offset in `text`.
pub(crate) fn next_word_end(text: &str) -> usize {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() && chars[i].1.is_whitespace() && chars[i].1 != '\n' {
        i += 1;
    }
    if i < chars.len() && chars[i].1 == '\n' {
        i += 1;
    } else if i < chars.len() {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let first = word(chars[i].1);
        while i < chars.len() && chars[i].1 != '\n' && !chars[i].1.is_whitespace() && word(chars[i].1) == first {
            i += 1;
        }
    }
    chars.get(i).map(|x| x.0).unwrap_or(text.len())
}

/// A diagnostic placed in the text: byte offsets, how bad, what it says.
#[derive(Clone, Debug)]
pub(crate) struct Mark {
    pub(crate) from: usize,
    pub(crate) to: usize,
    pub(crate) error: bool,
    pub(crate) message: String,
}

/// Points of every editor's text; Ctrl+wheel, Ctrl+= and Ctrl+- change it for all of them.
pub(crate) static FONT_PT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(10);

/// The editors' text size, points.
pub fn font_size() -> i32 {
    FONT_PT.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sets every editor's text size, 6 to 40 points; open editors follow when they next paint.
pub fn set_font_size(pt: i32) {
    FONT_PT.store(pt.clamp(6, 40), std::sync::atomic::Ordering::Relaxed);
}

/// Lines from which a long file's fold regions wait for typing to stop.
pub(crate) const LONG_FILE: usize = 20_000;

/// A value for each of `n` lines - its length, say - worked out again after an edit for the
/// lines it touched (`span`, as they are now) only, the others moved with them. `None`: all.
pub fn respan<T: Clone>(old: &[T], n: usize, span: Option<(usize, usize)>, f: impl Fn(usize) -> T) -> Vec<T> {
    let all = || (0..n).map(&f).collect::<Vec<T>>();
    let Some((l0, l1)) = span.filter(|_| !old.is_empty()) else { return all() };
    let delta = n as isize - old.len() as isize;
    let (l0, l1) = (l0.min(n), l1.min(n.saturating_sub(1)));
    let mut out = old[..l0.min(old.len())].to_vec();
    if l0 <= l1 {
        out.extend((l0..=l1).map(&f));
    }
    let after = l1 as isize + 1 - delta;
    if after >= 0 && (after as usize) <= old.len() {
        out.extend_from_slice(&old[after as usize..]);
    }
    if out.len() != n {
        return all();
    }
    out
}

/// States at the start of each of `n` lines - in a block comment, how deep in brackets - worked
/// out again after an edit: `old` as they were, `span` the lines (as they are now) the edit
/// touched, `step` a line's state from the one before it. Those before the edit are kept; once
/// past it a line starts as it did, the rest are the old ones. `None` for the span: all again.
pub fn restate<T: Copy + PartialEq>(old: &[T], n: usize, span: Option<(usize, usize)>, first: T, step: impl Fn(usize, T) -> T) -> Vec<T> {
    let n = n.max(1);
    let (mut out, l1) = match span.filter(|_| !old.is_empty()) {
        Some((l0, l1)) => (old[..=l0.min(old.len() - 1).min(n - 1)].to_vec(), l1),
        None => (vec![first], 0),
    };
    let delta = n as isize - old.len() as isize;
    while out.len() < n {
        let i = out.len() - 1;
        let next = step(i, out[i]);
        let j = i + 1;
        if span.is_some() && j > l1 {
            let oj = j as isize - delta;
            if oj >= 0 && (oj as usize) < old.len() && old[oj as usize] == next {
                out.extend_from_slice(&old[oj as usize..]);
                break;
            }
        }
        out.push(next);
    }
    out.truncate(n);
    out
}

/// An editor's state that does not depend on the system: what the text is, where the caret and the
/// view are, what is folded, found, marked. Each system's view keeps one and measures and draws it.
pub(crate) struct Core {
    /// The size the letters were made at - behind [`font_size`] after a zoom elsewhere.
    pub(crate) pt: i32,
    /// The face the letters were made in - behind Options after it names another.
    pub(crate) face: String,
    pub(crate) model: Model,
    pub(crate) lang: Language,
    pub(crate) line_h: i32,
    pub(crate) char_w: i32,
    /// The first line shown.
    pub(crate) top: usize,
    /// How far the text is scrolled right, device pixels.
    pub(crate) left: i32,
    /// Block-comment state at the start of each line, worked out again after an edit.
    pub(crate) comments: Vec<bool>,
    pub(crate) comments_for: usize,
    pub(crate) edits: usize,
    pub(crate) dragging: bool,
    pub(crate) high_surrogate: Option<u16>,
    /// A key already acted on whose character is still to come.
    pub(crate) swallow_char: bool,
    pub(crate) marks: Vec<Mark>,
    /// Places that can fold, (first line, last line), worked out for `regions_for` edits.
    pub(crate) regions: Vec<(usize, usize)>,
    pub(crate) regions_for: usize,
    /// The folded ones, by first line: their lines after the first are hidden.
    pub(crate) folded: Vec<(usize, usize)>,
    /// The lines shown, one per row on screen, in order - every line when nothing is folded.
    /// Each row on screen: its line, and where in the line it begins (past 0 when a long line
    /// is wrapped onto rows below).
    pub(crate) rows: Vec<(usize, usize)>,
    /// Word Wrap: columns a row holds (0 off), and what the rows were worked out for.
    pub(crate) wrap_cols: usize,
    pub(crate) rows_cols: usize,
    /// The find bar's choices: case, whole word, regular expression - kept while the file is open.
    pub(crate) opts: crate::model::FindOpts,
    /// Code lenses: a line, the place they speak of, their words ("3 references").
    pub(crate) lenses: Vec<(usize, (u32, u32), String)>,
    /// Bookmarked lines, from 0.
    pub(crate) bookmarks: Vec<usize>,
    /// Alt+drag: where the box began, (line, column in characters).
    pub(crate) box_from: Option<(usize, usize)>,
    /// The tip is a Peek Definition: it stays while the pointer moves, until Esc or a change.
    pub(crate) peeking: bool,
    /// The tip is Parameter Info: it stays while the call's arguments are typed, asked again
    /// after each change so the argument being typed is the one marked, until `)` or Esc.
    pub(crate) signing: bool,
    /// At a call's argument: the list of what fits waits for Parameter Info - a call the server
    /// knows; a name it does not (`ur.mess(`) gets no list of everything, but its wavy line.
    pub(crate) args_list: bool,
    /// Where the word began when the list was asked for: an answer for another place - the caret
    /// gone on, a quick hand ahead of the server - is passed by.
    pub(crate) list_at: usize,
    /// Every completion the server gave; the list shows those that start with what is typed.
    pub(crate) all_items: Vec<crate::lsp::Completion>,
    /// Completions of its own, with no language server: the list opens as a word is typed, or
    /// with Ctrl+Space ([`set_words`]).
    pub(crate) words: Vec<crate::lsp::Completion>,
    /// After `name.`: the words of `name` - a table's columns ([`set_members`]).
    pub(crate) members: Vec<(String, Vec<crate::lsp::Completion>)>,
    /// A line round it, as a form's text box has ([`set_framed`]).
    pub(crate) framed: bool,
    /// Edits since the file was opened, as the server counts versions.
    pub version: i64,
    /// What is being found, and every place it is - worked out again after each edit.
    pub(crate) query: String,
    pub(crate) hits: Vec<(usize, usize)>,
    pub(crate) hits_for: usize,
    /// Lines with a breakpoint, from 0.
    pub(crate) breakpoints: Vec<usize>,
    /// The line the debugger is stopped at, from 0.
    pub(crate) current: Option<usize>,
    /// Lines in the text at the last edit - for moving breakpoints with the lines they are on.
    pub(crate) lines_were: usize,
    /// Breakpoints with a condition, from 0.
    pub(crate) conditional: Vec<usize>,
    /// Breakpoints turned off in the Breakpoints window: drawn hollow, not stopped at.
    pub(crate) disabled: Vec<usize>,
    /// Code coverage: each measured line (from 0) and whether the tests ran it.
    pub(crate) coverage: std::collections::HashMap<usize, bool>,
    /// The lines changed since git's last commit of the file.
    pub(crate) changes: std::collections::HashMap<usize, Change>,
    /// The tests' lines and names, as of `tests_for` edits.
    pub(crate) tests: Vec<(usize, String)>,
    pub(crate) tests_for: usize,
    pub(crate) clicked_test: Option<String>,
    /// Tracepoints' lines (from 0).
    pub(crate) tracepoints: Vec<usize>,
    /// The selections Expand Selection grew from, for Shrink Selection.
    pub(crate) grown: Vec<(usize, usize)>,
    /// Inlay hints by line (from 0).
    pub(crate) hints: Vec<(usize, String)>,
    /// How deep in brackets each line begins, as of `depths_for` edits.
    pub(crate) depths: Vec<i32>,
    pub(crate) depths_for: usize,
    /// The lines sticky scroll holds at the top now.
    pub(crate) sticky: Vec<usize>,
    /// A grey suggestion after the caret.
    pub(crate) ghost: Option<Ghost>,
    /// UTF-16 units of the last suggestion taken, whole or in part.
    pub(crate) last_taken: usize,
    /// Each edit's count and what it touched in the buffer (`Buffer::take_touched`): what a
    /// long file's comments, brackets, tests and folds are worked out again from, not all of it.
    pub(crate) log: Vec<(usize, usize, usize)>,
    /// How many lines the tests and the fold regions were found in.
    pub(crate) tests_lines: usize,
    pub(crate) regions_lines: usize,
    /// The fold regions only moved with the lines after an edit (a long file): found again
    /// properly once typing stops.
    pub(crate) regions_late: bool,
    /// Each line's length in characters, for the scroll bar across, as of `widths_for` edits.
    pub(crate) widths: Vec<usize>,
    pub(crate) widths_for: usize,
}

impl Core {
    /// An editor's state for `text`, coloured as `lang`, its letters `line_h` high and `char_w` wide.
    pub(crate) fn new(text: &str, lang: Language, line_h: i32, char_w: i32) -> Core {
        Core { pt: font_size(), face: crate::prefs::get().font, model: Model::new(text), lang, line_h, char_w, top: 0, left: 0, comments: vec![], comments_for: usize::MAX, edits: 0, dragging: false, high_surrogate: None, swallow_char: false, marks: vec![], box_from: None, opts: Default::default(), lenses: vec![], bookmarks: vec![], regions: vec![], regions_for: usize::MAX, folded: vec![], rows: vec![], wrap_cols: 0, rows_cols: 0, peeking: false, signing: false, args_list: false, list_at: usize::MAX, all_items: vec![], words: vec![], members: vec![], framed: false, version: 1, query: String::new(), hits: vec![], hits_for: usize::MAX, breakpoints: vec![], current: None, lines_were: 0, conditional: vec![], disabled: vec![], coverage: Default::default(), changes: Default::default(), tests: vec![], tests_for: usize::MAX, clicked_test: None, tracepoints: vec![], grown: vec![], hints: vec![], depths: vec![], depths_for: usize::MAX, sticky: vec![], ghost: None, last_taken: 0, log: vec![], tests_lines: 0, regions_lines: 0, regions_late: false, widths: vec![], widths_for: usize::MAX }
    }
}

impl Core {
    pub(crate) fn gutter(&self) -> i32 {
        // Line numbers off (Options): no room for them, only for the marks and the folding boxes.
        let digits = if crate::prefs::get().line_numbers { self.model.buf.line_count().to_string().len().max(3) as i32 } else { 0 };
        // Room at the left for a breakpoint's dot and the debugger's arrow; at the right, the
        // folding boxes.
        self.line_h + digits * self.char_w + self.char_w * 4
    }

    /// The fold regions and the rows shown again, when the text changed: `ends` measures a line
    /// (each character's byte offset, the character, where it ends across) when Word Wrap is on.
    pub(crate) fn refresh_rows_with(&mut self, ends: &mut dyn FnMut(&str) -> Vec<(usize, char, i32)>) {
        let n = self.model.buf.line_count();
        if self.regions_for != self.edits || self.rows.is_empty() || self.rows.last().is_some_and(|l| l.0 >= n) || self.rows_cols != self.wrap_cols {
            if self.regions_for != self.edits {
                let n_now = self.model.buf.line_count();
                match self.changed_lines(self.regions_for) {
                    Some((l0, l1)) if n_now > LONG_FILE && self.regions_lines > 0 => {
                        // Moved with the lines for now: before the edit as they were, after it
                        // moved, round it grown or shrunk, inside it gone.
                        let delta = n_now as isize - self.regions_lines as isize;
                        let old_l1 = l1 as isize - delta;
                        let shift = |x: usize| if (x as isize) > old_l1 { (x as isize + delta).max(0) as usize } else { x };
                        self.regions = self.regions.iter().filter(|(a, _)| *a < l0 || (*a as isize) > old_l1).map(|(a, z)| (shift(*a), shift(*z))).filter(|(a, z)| z > a).collect();
                        self.regions_late = true;
                    }
                    _ => {
                        self.regions = crate::model::fold_regions(&self.model.buf.text());
                        self.regions_late = false;
                    }
                }
                self.regions_lines = n_now;
                self.regions_for = self.edits;
                // A fold whose block is gone opens; one still there keeps to its block's end.
                let regions = &self.regions;
                self.folded = self.folded.iter().filter_map(|(a, _)| regions.iter().find(|(r, _)| r == a).copied()).collect();
            }
            let cols = self.wrap_cols;
            let mut rows = Vec::with_capacity(n);
            // Wrapped: each line measured with the editor's font, in pixels.
            let max = cols as i32 * self.char_w;
            for l in (0..n).filter(|l| !self.folded.iter().any(|(a, z)| l > a && l <= z)) {
                if cols == 0 {
                    rows.push((l, 0));
                } else {
                    let s = self.model.buf.line(l);
                    rows.extend(wrap_by(&ends(&s), max).into_iter().map(|at| (l, at)));
                }
            }
            self.rows = rows;
            self.rows_cols = cols;
        }
    }

    /// The row a line is on - a hidden line's, the row of the fold that hides it.
    pub(crate) fn row_of(&self, line: usize) -> usize {
        // Not worked out yet (before the first paint): nothing is folded.
        if self.rows.is_empty() {
            return line;
        }
        let r = self.rows.partition_point(|x| x.0 < line);
        if self.rows.get(r).is_some_and(|x| x.0 == line) {
            r
        } else {
            r.saturating_sub(1)
        }
    }

    /// The row a place in a line is on - past the first when the line is wrapped.
    pub(crate) fn row_of_pos(&self, line: usize, col: usize) -> usize {
        let first = self.row_of(line);
        let mut r = first;
        while self.rows.get(r + 1).is_some_and(|x| x.0 == line && x.1 <= col) {
            r += 1;
        }
        r
    }

    /// Where a row begins in its line, and where it ends.
    pub(crate) fn seg_of(&self, row: usize) -> (usize, Option<usize>) {
        let Some(&(line, at)) = self.rows.get(row) else { return (0, None) };
        let end = self.rows.get(row + 1).filter(|x| x.0 == line).map(|x| x.1);
        (at, end)
    }

    /// Word Wrap's columns for a view `width` pixels wide (0 when it is off).
    pub(crate) fn set_wrap_width_for(&mut self, width: i32) {
        self.wrap_cols = if WORD_WRAP.load(std::sync::atomic::Ordering::Relaxed) {
            (((width - self.gutter()) / self.char_w.max(1)) - 2).max(20) as usize
        } else {
            0
        };
        if self.wrap_cols > 0 {
            self.left = 0;
        }
    }

    /// The line on a row.
    pub(crate) fn line_of(&self, row: usize) -> usize {
        if self.rows.is_empty() {
            return row.min(self.model.buf.line_count().saturating_sub(1));
        }
        self.rows.get(row).or(self.rows.last()).map(|x| x.0).unwrap_or(0)
    }

    pub(crate) fn row_count(&self) -> usize {
        if self.rows.is_empty() {
            return self.model.buf.line_count().max(1);
        }
        self.rows.len().max(1)
    }

    pub(crate) fn is_hidden(&self, line: usize) -> bool {
        self.folded.iter().any(|(a, z)| line > *a && line <= *z)
    }

    /// The rows a view `height` pixels high shows whole (one at least).
    pub(crate) fn rows_in(&self, height: i32) -> usize {
        (height / self.line_h.max(1)).max(1) as usize
    }

    /// The lines (first, last - as they are now) the edits after edit `since` touched; `None`
    /// when that is not known (never worked out, or longer ago than the log goes).
    pub(crate) fn changed_lines(&self, since: usize) -> Option<(usize, usize)> {
        if since == usize::MAX || self.log.first().is_none_or(|e| e.0 > since + 1) {
            return None;
        }
        let (mut low, mut tail) = (usize::MAX, usize::MAX);
        for &(_, l, t) in self.log.iter().filter(|e| e.0 > since) {
            low = low.min(l);
            tail = tail.min(t);
        }
        if low == usize::MAX {
            return None;
        }
        let len = self.model.buf.len();
        let low = low.min(len);
        let high = len.saturating_sub(tail).max(low);
        Some((self.model.buf.position(low).0, self.model.buf.position(high).0))
    }

    pub(crate) fn refresh_comments(&mut self) {
        let n = self.model.buf.line_count();
        if self.comments_for == self.edits && self.comments.len() == n {
            return;
        }
        let span = self.changed_lines(self.comments_for);
        let (lang, buf) = (self.lang, &self.model.buf);
        self.comments = restate(&self.comments, n, span, false, |i, open| line_tokens(lang, &buf.line(i), open).1);
        self.comments_for = self.edits;
    }

    /// The tests' ▶ found again: only near the lines an edit touched, the rest moved with them.
    pub(crate) fn refresh_tests(&mut self) {
        if self.tests_for == self.edits {
            return;
        }
        let n = self.model.buf.line_count();
        if self.lang != Language::Rust {
            self.tests = Vec::new();
        } else {
            match self.changed_lines(self.tests_for) {
                Some((l0, l1)) if self.tests_lines > 0 => {
                    let delta = n as isize - self.tests_lines as isize;
                    // An attribute may be a few lines above its fn.
                    let a = l0.saturating_sub(16);
                    let b = (l1 + 16).min(n - 1);
                    let from = a.saturating_sub(16);
                    let lines: Vec<String> = (from..=b).map(|i| self.model.buf.line(i)).collect();
                    let found: Vec<(usize, String)> = tests_in(&lines.join("\n")).into_iter().map(|(l, name)| (l + from, name)).filter(|(l, _)| *l >= a && *l <= b).collect();
                    let old_b = b as isize - delta;
                    let mut tests: Vec<(usize, String)> = self.tests.iter().filter(|(l, _)| *l < a).cloned().collect();
                    tests.extend(found);
                    tests.extend(self.tests.iter().filter(|(l, _)| (*l as isize) > old_b).map(|(l, name)| ((*l as isize + delta) as usize, name.clone())));
                    self.tests = tests;
                }
                _ => self.tests = tests_in(&self.model.buf.text()),
            }
        }
        self.tests_lines = n;
        self.tests_for = self.edits;
    }
}

/// Whether a letter is Thai's - its own font draws it.
pub(crate) fn is_thai(c: char) -> bool {
    ('\u{0E00}'..='\u{0E7F}').contains(&c)
}

/// A line cut where Thai begins and ends: (Thai or not, the piece).
pub(crate) fn script_runs(s: &str) -> Vec<(bool, &str)> {
    let mut out: Vec<(bool, &str)> = Vec::new();
    let mut start = 0;
    let mut thai = None;
    for (i, c) in s.char_indices() {
        let t = is_thai(c);
        match thai {
            Some(was) if was != t => {
                out.push((was, &s[start..i]));
                start = i;
                thai = Some(t);
            }
            None => thai = Some(t),
            _ => {}
        }
    }
    if start < s.len() {
        out.push((thai.unwrap_or(false), &s[start..]));
    }
    out
}

/// The identifier being typed before the caret - what a completion replaces.
pub(crate) fn word_before(v: &Core) -> (usize, String) {
    let (line, col) = v.model.buf.position(v.model.caret);
    let s = v.model.buf.line(line);
    let start = s[..col].char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map(|(i, _)| i).unwrap_or(col);
    (v.model.buf.line_start(line) + start, s[start..col].to_string())
}

/// What a key did, for the editor's window to follow up (the same keys on Windows and Linux).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum KeyDid {
    /// Taken; nothing more to do.
    Done,
    /// The caret or the choice moved.
    Moved,
    /// The words changed.
    Changed,
    /// The view moved a line (Ctrl+Up, Ctrl+Down), the caret stays.
    Scrolled,
    /// The words larger (1) or smaller (-1).
    Zoom(i32),
    /// Words for the clipboard; and whether the text changed (a cut).
    Copy(String, bool),
    /// The clipboard's words wanted ([`Core::paste`]).
    Paste,
}

/// Lines copied or cut whole (Ctrl+C or Ctrl+X with nothing chosen), as they went on the
/// clipboard: pasted, they go in above the caret's line, as Visual Studio puts them.
pub(crate) static LINE_CLIP: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

impl Core {
    /// Ctrl+C or Ctrl+X (`cut`): what is chosen - or, with nothing chosen, the caret's line whole.
    /// The words for the clipboard, and whether the text changed; None: nothing to copy.
    pub(crate) fn copy_or_cut(&mut self, cut: bool) -> Option<(String, bool)> {
        let s = self.model.selected_text();
        if !s.is_empty() {
            *LINE_CLIP.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if cut {
                self.model.insert("");
            }
            return Some((s, cut));
        }
        let line = if cut { self.model.cut_lines() } else { self.model.lines_text() };
        if line.is_empty() {
            return None;
        }
        *LINE_CLIP.lock().unwrap_or_else(|e| e.into_inner()) = Some(line.replace("\r\n", "\n"));
        Some((line, cut))
    }

    /// Ctrl+V: `s` (the clipboard's) at the caret - lines copied whole above the caret's line.
    pub(crate) fn paste(&mut self, s: &str) {
        let whole = LINE_CLIP.lock().unwrap_or_else(|e| e.into_inner()).as_deref() == Some(s.replace("\r\n", "\n").as_str());
        let m = &mut self.model;
        if whole && m.caret == m.anchor {
            let line = m.buf.position(m.caret).0;
            let col = m.caret - m.buf.line_start(line);
            let start = m.buf.line_start(line);
            m.caret = start;
            m.anchor = start;
            m.insert(s);
            // The caret stays where it was in its line, now below what came in.
            m.caret += col;
            m.anchor = m.caret;
        } else {
            m.insert(s);
        }
    }

    /// Visual Studio's editing keys besides the usual: Ctrl+L cuts the caret's line (Ctrl+Shift+L
    /// deletes it), Ctrl+Enter and Ctrl+Shift+Enter open a line above and below, Ctrl+U and
    /// Ctrl+Shift+U change case, Ctrl+] goes to the matching bracket (with Shift, choosing), Ctrl+W
    /// chooses the word, Ctrl+Backspace and Ctrl+Delete delete a word, Ctrl+Up and Ctrl+Down scroll a
    /// line, Ctrl+Shift+. and Ctrl+Shift+, zoom, Ctrl+Shift+Z redoes, Shift+Delete cuts,
    /// Ctrl+Insert copies, Shift+Insert pastes. None: not one of them.
    pub(crate) fn vs_key(&mut self, vk: u16, ctrl: bool, shift: bool) -> Option<KeyDid> {
        let m = &mut self.model;
        Some(match (vk, ctrl, shift) {
            (0x4C, true, false) => {
                let s = m.cut_lines();
                if !s.is_empty() {
                    *LINE_CLIP.lock().unwrap_or_else(|e| e.into_inner()) = Some(s.clone());
                }
                KeyDid::Copy(s, true)
            }
            (0x4C, true, true) => {
                m.cut_lines();
                KeyDid::Changed
            }
            (0x0D, true, _) => {
                m.open_line(!shift);
                KeyDid::Changed
            }
            (0x55, true, _) => {
                m.change_case(shift);
                KeyDid::Changed
            }
            (0xDD, true, _) => {
                if m.go_to_brace(shift) {
                    KeyDid::Moved
                } else {
                    KeyDid::Done
                }
            }
            (0x57, true, false) => {
                let at = m.caret;
                m.select_word(at);
                KeyDid::Moved
            }
            (0x08, true, _) => {
                m.delete_word(true);
                KeyDid::Changed
            }
            (0x2E, true, _) => {
                m.delete_word(false);
                KeyDid::Changed
            }
            (0x26 | 0x28, true, false) => {
                let by: i64 = if vk == 0x26 { -1 } else { 1 };
                self.top = (self.top as i64 + by).clamp(0, self.row_count().saturating_sub(1) as i64) as usize;
                KeyDid::Scrolled
            }
            (0xBE, true, true) => KeyDid::Zoom(1),
            (0xBC, true, true) => KeyDid::Zoom(-1),
            (0x5A, true, true) => {
                m.redo();
                KeyDid::Changed
            }
            (0x2E, false, true) => self.copy_or_cut(true).map_or(KeyDid::Done, |(s, c)| KeyDid::Copy(s, c)),
            (0x2D, true, false) => self.copy_or_cut(false).map_or(KeyDid::Done, |(s, c)| KeyDid::Copy(s, c)),
            (0x2D, false, true) => KeyDid::Paste,
            _ => return None,
        })
    }

    /// The usual keys: the arrows, Home, End, Page Up and Down (with Ctrl a word or the file's
    /// ends, with Shift choosing; up or down past a folded block, not into it), Delete, Ctrl+A,
    /// Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+Z and Ctrl+Y. `page`: the lines a page moves. None: not one.
    pub(crate) fn plain_key(&mut self, vk: u16, ctrl: bool, shift: bool, page: usize) -> Option<KeyDid> {
        let m = match vk {
            0x25 => Some(if ctrl { Move::WordLeft } else { Move::Left }),
            0x27 => Some(if ctrl { Move::WordRight } else { Move::Right }),
            0x26 => Some(Move::Up),
            0x28 => Some(Move::Down),
            0x24 => Some(if ctrl { Move::Top } else { Move::Home }),
            0x23 => Some(if ctrl { Move::Bottom } else { Move::End }),
            0x21 => Some(Move::PageUp(page)),
            0x22 => Some(Move::PageDown(page)),
            _ => None,
        };
        if let Some(m) = m {
            let up = matches!(m, Move::Up | Move::PageUp(_));
            self.model.move_caret(m, shift);
            // Up or down into a folded block: past it, not into it.
            let (line, _) = self.model.buf.position(self.model.caret);
            if matches!(m, Move::Up | Move::Down | Move::PageUp(_) | Move::PageDown(_)) && self.is_hidden(line) {
                if let Some(&(a, z)) = self.folded.iter().find(|(a, z)| line > *a && line <= *z) {
                    let to = if up { a } else { (z + 1).min(self.model.buf.line_count() - 1) };
                    let to = if !up && self.is_hidden(to) { a } else { to };
                    let md = &mut self.model;
                    let s = md.buf.line(to);
                    md.caret = md.buf.line_start(to) + s.len().min(md.caret - md.buf.line_start(line)).min(s.len());
                    while !s.is_char_boundary(md.caret - md.buf.line_start(to)) {
                        md.caret -= 1;
                    }
                    if !shift {
                        md.anchor = md.caret;
                    }
                }
            }
            return Some(KeyDid::Moved);
        }
        let md = &mut self.model;
        Some(match (vk, ctrl) {
            (0x2E, _) => {
                md.delete_forward();
                KeyDid::Changed
            }
            (0x41, true) => {
                md.select_all();
                KeyDid::Moved
            }
            (0x43, true) | (0x58, true) => self.copy_or_cut(vk == 0x58).map_or(KeyDid::Done, |(s, c)| KeyDid::Copy(s, c)),
            (0x56, true) => KeyDid::Paste,
            (0x5A, true) => {
                md.undo();
                KeyDid::Changed
            }
            (0x59, true) => {
                md.redo();
                KeyDid::Changed
            }
            _ => return None,
        })
    }

    /// Letters typed (`s`: one letter, `"\u{8}"` Backspace, `"\t"` Tab, `"\n"` Enter), as an editor
    /// takes them: at every caret when there are several; Backspace takes a pair of brackets
    /// typed together; Tab a snippet's next field, the chosen lines indented (Shift: outdented), a
    /// snippet's word made code, else spaces to the next stop; a bracket or a quote comes with its
    /// closer; in Rust `ui:` is `ui.` and `Type.` is `Type::`. What was typed in the end (`::`
    /// for `.`), or None when nothing was.
    pub(crate) fn type_str(&mut self, s: &str, shift: bool) -> Option<String> {
        let lang = self.lang;
        let m = &mut self.model;
        if !m.extra.is_empty() {
            match s {
                "\u{8}" => m.backspace_all(),
                "\n" => m.type_all("\n"),
                "\t" => m.type_all(&crate::prefs::indent()),
                s => m.type_all(s),
            }
            return Some(s.to_string());
        }
        match s {
            "\u{8}" => {
                if lang == Language::Text || !m.backspace_pair() {
                    m.backspace();
                }
            }
            "\t" => {
                if !shift && m.next_snippet_field() {
                    // A snippet's next field.
                } else if m.caret != m.anchor && m.selected_text().contains('\n') || shift {
                    m.indent_lines(shift);
                } else if lang == Language::Rust && m.expand_snippet() {
                    // A snippet's word before the caret: its code.
                } else {
                    let (line, col) = m.buf.position(m.caret);
                    let chars = m.buf.line(line)[..col].chars().count();
                    m.insert(&" ".repeat(4 - chars % 4));
                }
            }
            "\n" => m.type_text("\n"),
            s => {
                let mut s = s.to_string();
                // `ui::` is `ui.`: the first `:` taken back, a `.` typed instead.
                if s == ":" && lang == Language::Rust && m.caret == m.anchor && m.colon_after_variable() {
                    m.backspace();
                    s = ".".to_string();
                }
                // `MessageBoxButtons.` is `MessageBoxButtons::`, as C# hands type it.
                if s == "." && lang == Language::Rust && m.caret == m.anchor && m.dot_after_type() {
                    s = "::".to_string();
                }
                // A bracket or a quote comes with its closer, as in Visual Studio Code.
                let paired = lang != Language::Text && s.chars().count() == 1 && m.type_paired(s.chars().next().unwrap_or(' '));
                if !paired {
                    m.type_text(&s);
                }
                return Some(s);
            }
        }
        Some(s.to_string())
    }
}

impl Core {
    /// The text changed: a breakpoint or a bookmark below moves with its line, the caches learn
    /// what was touched, the version goes up, a grey suggestion and the server's old marks go.
    pub(crate) fn note_change(&mut self) {
        // Lines added or taken away above a breakpoint move it with its line.
        let now = self.model.buf.line_count();
        if self.lines_were != 0 && now != self.lines_were {
            let at = self.model.buf.position(self.model.caret).0;
            let d = now as isize - self.lines_were as isize;
            let from = if d > 0 { at as isize - d } else { at as isize };
            for b in self.breakpoints.iter_mut().chain(self.bookmarks.iter_mut()) {
                if *b as isize > from {
                    *b = (*b as isize + d).max(0) as usize;
                }
            }
            self.breakpoints.dedup();
            self.bookmarks.dedup();
        }
        self.lines_were = now;
        self.edits += 1;
        // What it touched (all of it when the buffer was made anew), for the caches.
        let (low, tail) = self.model.buf.take_touched().unwrap_or((0, 0));
        self.log.push((self.edits, low, tail));
        if self.log.len() > 512 {
            self.log.drain(..256);
        }
        self.version += 1;
        // Typed on, or anything else changed: the suggestion was for what was there before.
        self.ghost = None;
        // Old marks point at text that moved; the server sends fresh ones.
        self.marks.clear();
    }

    /// Folds the block that starts at `line`, or opens it (the caret inside goes to its first
    /// line). The rows are to be worked out again after it.
    pub(crate) fn toggle_fold(&mut self, line: usize) {
        if let Some(i) = self.folded.iter().position(|(a, _)| *a == line) {
            self.folded.remove(i);
        } else if let Some(&r) = self.regions.iter().find(|(a, _)| *a == line) {
            self.folded.push(r);
            self.folded.sort();
            let m = &mut self.model;
            let (cl, _) = m.buf.position(m.caret);
            if cl > r.0 && cl <= r.1 {
                m.caret = m.buf.line_start(r.0) + m.buf.line(r.0).len();
                m.anchor = m.caret;
            }
        }
    }
}

/// A token's colour: the theme's `--code-*` variable's name, and the colour when the theme has
/// none, on a light ground and on a dark one (Visual Studio's). None: the words' own colour.
pub(crate) fn token_colour(t: crate::syntax::Token) -> Option<(&'static str, (u8, u8, u8), (u8, u8, u8))> {
    use crate::syntax::Token;
    Some(match t {
        Token::Keyword => ("--code-keyword", (0x00, 0x4f, 0xa8), (0x56, 0x9c, 0xd6)),
        Token::Type => ("--code-type", (0x12, 0x85, 0x5f), (0x4e, 0xc9, 0xb0)),
        Token::String => ("--code-string", (0xa3, 0x15, 0x15), (0xce, 0x91, 0x78)),
        Token::Number => ("--code-number", (0x09, 0x86, 0x58), (0xb5, 0xce, 0xa8)),
        Token::Comment => ("--code-comment", (0x6a, 0x73, 0x7d), (0x6a, 0x99, 0x55)),
        Token::Macro => ("--code-macro", (0x79, 0x5e, 0x26), (0xdc, 0xdc, 0xaa)),
        Token::Attribute => ("--code-attribute", (0x80, 0x80, 0x80), (0x9c, 0x9c, 0x9c)),
        Token::Plain => return None,
    })
}

impl Core {
    /// The bracket by the caret and its match: in a long file, looked for within 1,000 lines
    /// either side (a whole file's text read at every caret move was slow).
    pub(crate) fn brace_pair(&self) -> Option<(usize, usize)> {
        let buf = &self.model.buf;
        let n = buf.line_count();
        if n <= 3000 {
            return crate::model::matching_brace(&buf.text(), self.model.caret);
        }
        let line = buf.position(self.model.caret).0;
        let (a, b) = (line.saturating_sub(1000), (line + 1000).min(n - 1));
        let from = buf.line_start(a);
        let to = if b + 1 < n { buf.line_start(b + 1) } else { buf.len() };
        crate::model::matching_brace(&buf.slice(from, to), self.model.caret - from).map(|(x, y)| (x + from, y + from))
    }
}
