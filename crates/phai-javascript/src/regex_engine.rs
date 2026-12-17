//! The regular expression engine (ECMA-262 22.2.2 Pattern Semantics, Annex B.1.2).
//!
//! A pattern that `regexp::validate_pattern` accepted is parsed into a tree, then compiled to
//! instructions for a backtracking machine. The machine keeps every choice on an explicit
//! stack (never Rust recursion), counts its steps and the bytes that stack holds, and stops
//! with `Limit` past either bound: a pattern that would backtrack for ever, such as
//! `(a+)+b` on a long text of `a`s, ends as an error the caller throws, not as a hang or a
//! crash. The parser and compiler recurse once per nesting level, which the validator bounds.
//!
//! Semantics kept from the specification: the captures of a quantified atom are reset at each
//! iteration (RepeatMatcher step 4), an iteration past the minimum that matches empty fails,
//! lookarounds are atomic and lookbehinds match right to left, a capture is set when its group
//! is left (so a backreference inside it sees the earlier value), case-insensitive matching
//! compares Canonicalize(ch) (simple case folding with `u`/`v`, toUppercase without).
//!
//! Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). Phai License 1.0.

use std::collections::HashMap;
use std::sync::OnceLock;

const MAX_CP: u32 = 0x10FFFF;
/// Steps one exec may take, and bytes its backtracking stack may hold.
pub const MAX_STEPS: u64 = 200_000_000;
pub const MAX_STACK_BYTES: usize = 64 << 20;

#[derive(Debug)]
pub enum CompileError {
    Syntax(String),
    Unsupported(String),
}

/// Why a match stopped before it was decided.
#[derive(Debug, PartialEq, Eq)]
pub enum Limit {
    Steps,
    Memory,
    /// The host's check (`tick`) said to stop.
    Host,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Flags {
    pub d: bool,
    pub g: bool,
    pub i: bool,
    pub m: bool,
    pub s: bool,
    pub u: bool,
    pub v: bool,
    pub y: bool,
}

impl Flags {
    pub fn parse(f: &str) -> Option<Flags> {
        let mut r = Flags::default();
        for c in f.chars() {
            let slot = match c {
                'd' => &mut r.d,
                'g' => &mut r.g,
                'i' => &mut r.i,
                'm' => &mut r.m,
                's' => &mut r.s,
                'u' => &mut r.u,
                'v' => &mut r.v,
                'y' => &mut r.y,
                _ => return None,
            };
            if *slot {
                return None;
            }
            *slot = true;
        }
        if r.u && r.v {
            return None;
        }
        Some(r)
    }
}

// ------------------------------------------------------------------------ character sets

/// A set of characters: sorted, disjoint, non-adjacent inclusive ranges.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ranges(pub Vec<(u32, u32)>);

impl Ranges {
    pub fn new(v: Vec<(u32, u32)>) -> Ranges {
        Ranges::from_unsorted(v)
    }
}

impl Ranges {
    fn single(c: u32) -> Ranges {
        Ranges(vec![(c, c)])
    }
    fn from_unsorted(mut v: Vec<(u32, u32)>) -> Ranges {
        v.sort_unstable();
        let mut out: Vec<(u32, u32)> = Vec::with_capacity(v.len());
        for (a, b) in v {
            match out.last_mut() {
                Some(l) if a <= l.1.saturating_add(1) => l.1 = l.1.max(b),
                _ => out.push((a, b)),
            }
        }
        Ranges(out)
    }
    fn union(&self, o: &Ranges) -> Ranges {
        let mut v = self.0.clone();
        v.extend_from_slice(&o.0);
        Ranges::from_unsorted(v)
    }
    fn complement(&self, max: u32) -> Ranges {
        let mut out = Vec::new();
        let mut next = 0u32;
        for &(a, b) in &self.0 {
            if a > max {
                break;
            }
            if a > next {
                out.push((next, a - 1));
            }
            next = b.saturating_add(1);
        }
        if next <= max {
            out.push((next, max));
        }
        Ranges(out)
    }
    fn intersect(&self, o: &Ranges) -> Ranges {
        let (mut i, mut j) = (0, 0);
        let mut out = Vec::new();
        while i < self.0.len() && j < o.0.len() {
            let (a1, b1) = self.0[i];
            let (a2, b2) = o.0[j];
            let (a, b) = (a1.max(a2), b1.min(b2));
            if a <= b {
                out.push((a, b));
            }
            if b1 < b2 {
                i += 1;
            } else {
                j += 1;
            }
        }
        Ranges(out)
    }
    fn subtract(&self, o: &Ranges) -> Ranges {
        self.intersect(&o.complement(MAX_CP))
    }
    pub fn contains(&self, c: u32) -> bool {
        self.0
            .binary_search_by(|&(a, b)| {
                if b < c {
                    std::cmp::Ordering::Less
                } else if a > c {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }
}

/// A class's value: characters, and with `v` strings of more (or fewer) than one character.
#[derive(Clone, Debug, Default)]
pub struct ClassVal {
    pub chars: Ranges,
    pub strings: Vec<Vec<u32>>,
}

impl ClassVal {
    pub fn of(r: Ranges) -> ClassVal {
        ClassVal { chars: r, strings: Vec::new() }
    }
    fn union(mut self, o: ClassVal) -> ClassVal {
        self.chars = self.chars.union(&o.chars);
        for s in o.strings {
            if !self.strings.contains(&s) {
                self.strings.push(s);
            }
        }
        self
    }
    fn intersect(self, o: &ClassVal) -> ClassVal {
        ClassVal {
            chars: self.chars.intersect(&o.chars),
            strings: self.strings.into_iter().filter(|s| o.strings.contains(s)).collect(),
        }
    }
    fn subtract(self, o: &ClassVal) -> ClassVal {
        ClassVal {
            chars: self.chars.subtract(&o.chars),
            strings: self.strings.into_iter().filter(|s| !o.strings.contains(s)).collect(),
        }
    }
}

// ------------------------------------------------------------------------ case folding

fn is_lead(c: u32) -> bool {
    (0xD800..0xDC00).contains(&c)
}
fn is_trail(c: u32) -> bool {
    (0xDC00..0xE000).contains(&c)
}

/// Simple case folding (CaseFolding.txt, statuses C and S), from the standard library's case
/// mappings: lowercase of the single-character uppercase, with the characters where folding
/// differs from that.
fn simple_fold(c: u32) -> u32 {
    let Some(ch) = char::from_u32(c) else { return c };
    match c {
        // Folding keeps these (no C/S entry), though their uppercase lowercases elsewhere.
        0x130 | 0x131 => return c,
        // Cherokee folds to the uppercase letters.
        0x13F8..=0x13FD => return c - 8,
        0xAB70..=0xABBF => return c - 0xAB70 + 0x13A0,
        0x13A0..=0x13F5 => return c,
        // Folded to a precomposed letter with the same full folding.
        0x1FD3 => return 0x390,
        0x1FE3 => return 0x3B0,
        0xFB05 => return 0xFB06,
        _ => {}
    }
    let mut up = ch.to_uppercase();
    let u = match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => ch,
    };
    let mut lo = u.to_lowercase();
    match (lo.next(), lo.next()) {
        (Some(l), None) => l as u32,
        _ => {
            let mut lo = ch.to_lowercase();
            match (lo.next(), lo.next()) {
                (Some(l), None) => l as u32,
                _ => c,
            }
        }
    }
}

/// Canonicalize (22.2.2.7.3).
pub fn canonicalize(c: u32, unicode: bool) -> u32 {
    if unicode {
        return simple_fold(c);
    }
    let Some(ch) = char::from_u32(c) else { return c };
    let mut up = ch.to_uppercase();
    let cu = match (up.next(), up.next()) {
        (Some(u), None) if (u as u32) <= 0xFFFF => u as u32,
        _ => return c,
    };
    if c >= 128 && cu < 128 {
        return c;
    }
    cu
}

/// The characters that canonicalize alike, in groups of two or more (built once).
fn fold_groups(unicode: bool) -> &'static Vec<Vec<u32>> {
    static U: OnceLock<Vec<Vec<u32>>> = OnceLock::new();
    static N: OnceLock<Vec<Vec<u32>>> = OnceLock::new();
    let cell = if unicode { &U } else { &N };
    cell.get_or_init(|| {
        let max = if unicode { MAX_CP } else { 0xFFFF };
        let mut by: HashMap<u32, Vec<u32>> = HashMap::new();
        for c in 0..=max {
            if (0xD800..0xE000).contains(&c) {
                continue;
            }
            let k = canonicalize(c, unicode);
            if k != c {
                by.entry(k).or_default().push(c);
            }
        }
        let mut out = Vec::new();
        for (k, mut v) in by {
            if !v.contains(&k) {
                v.push(k);
            }
            v.sort_unstable();
            out.push(v);
        }
        out.sort_unstable();
        out
    })
}

/// The set and every character that canonicalizes as one of its members does.
fn close(r: &Ranges, unicode: bool) -> Ranges {
    let mut add = Vec::new();
    for g in fold_groups(unicode) {
        if g.iter().any(|&c| r.contains(c)) {
            add.extend(g.iter().map(|&c| (c, c)));
        }
    }
    if add.is_empty() {
        return r.clone();
    }
    r.union(&Ranges::from_unsorted(add))
}

// ------------------------------------------------------------------------ predefined sets

fn digits() -> Ranges {
    Ranges(vec![(0x30, 0x39)])
}
fn word() -> Ranges {
    Ranges(vec![(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)])
}
fn space() -> Ranges {
    let mut v = vec![(9, 13), (0x20, 0x20), (0xA0, 0xA0), (0x1680, 0x1680), (0x2000, 0x200A)];
    v.extend([(0x2028, 0x2029), (0x202F, 0x202F), (0x205F, 0x205F), (0x3000, 0x3000), (0xFEFF, 0xFEFF)]);
    Ranges::from_unsorted(v)
}
fn line_terminators() -> Ranges {
    Ranges(vec![(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)])
}

// ------------------------------------------------------------------------ the tree

#[derive(Debug)]
enum Node {
    Empty,
    Char(u32),
    Any,
    /// A class: its value and whether it is negated ([^...] without `v`).
    Class(Box<ClassVal>, bool),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Capture(u32, Box<Node>),
    Look { behind: bool, neg: bool, body: Box<Node> },
    BackRef(Vec<u32>),
    Bol,
    Eol,
    Word(bool),
    Repeat { body: Box<Node>, min: u64, max: u64, greedy: bool, caps: (u32, u32) },
    /// (?ims-ims: ...): the flags set and cleared inside.
    Mods { add: u8, remove: u8, body: Box<Node> },
}

const F_I: u8 = 1;
const F_M: u8 = 2;
const F_S: u8 = 4;

struct Parser<'a> {
    s: &'a [u32],
    i: usize,
    u: bool,
    v: bool,
    b: bool,
    n: bool,
    total_caps: u32,
    next_cap: u32,
    names: Vec<(Vec<u32>, u32)>,
    /// \k<name> refers to groups named so anywhere: resolved after the parse.
    pending: Vec<(usize, Vec<u32>)>,
    refs: Vec<Vec<u32>>,
    /// Case-insensitive here (the flag, or a modifier around).
    icase: bool,
}

/// Counts the capturing groups and notes whether any is named (CountLeftCapturingParensWithin).
fn prescan(s: &[u32], v: bool) -> (u32, bool) {
    let (mut caps, mut named) = (0u32, false);
    let mut i = 0;
    let mut class = 0usize;
    while i < s.len() {
        match s[i] {
            0x5C => i += 1,
            0x5B if v => class += 1,
            0x5B if class == 0 => class = 1,
            0x5D if class > 0 => class -= 1,
            0x28 if class == 0 => {
                if s.get(i + 1) != Some(&0x3F) {
                    caps += 1;
                } else if s.get(i + 2) == Some(&0x3C) && !matches!(s.get(i + 3), Some(&0x3D) | Some(&0x21)) {
                    caps += 1;
                    named = true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (caps, named)
}

fn hexval(c: u32) -> Option<u32> {
    char::from_u32(c)?.to_digit(16)
}

impl Parser<'_> {
    /// A set closed under case folding when matching ignores case (so its complement and its
    /// intersections are right: 22.2.2.9 CharacterComplement, MaybeSimpleCaseFolding).
    fn fold(&self, r: Ranges) -> Ranges {
        if self.icase {
            close(&r, self.u || self.v)
        } else {
            r
        }
    }

    fn peek(&self) -> Option<u32> {
        self.s.get(self.i).copied()
    }
    fn at(&self, k: usize) -> Option<u32> {
        self.s.get(self.i + k).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c as u32) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn disjunction(&mut self) -> Result<Node, CompileError> {
        let mut alts = vec![self.alternative()?];
        while self.eat('|') {
            alts.push(self.alternative()?);
        }
        Ok(if alts.len() == 1 { alts.pop().unwrap() } else { Node::Alt(alts) })
    }

    fn alternative(&mut self) -> Result<Node, CompileError> {
        let mut terms = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' as u32 || c == ')' as u32 {
                break;
            }
            let caps_before = self.next_cap;
            let (atom, quantifiable) = self.term()?;
            let atom = if quantifiable { self.quantifier(atom, caps_before)? } else { atom };
            terms.push(atom);
        }
        Ok(match terms.len() {
            0 => Node::Empty,
            1 => terms.pop().unwrap(),
            _ => Node::Seq(terms),
        })
    }

    /// A {n}, {n,}, {n,m} quantifier at the cursor: its bounds and length.
    fn braced(&self) -> Option<(u64, u64, usize)> {
        let mut k = self.i + 1;
        let num = |k: &mut usize| -> Option<u64> {
            let st = *k;
            let mut v: u64 = 0;
            while *k < self.s.len() && (0x30..=0x39).contains(&self.s[*k]) {
                v = v.saturating_mul(10).saturating_add((self.s[*k] - 0x30) as u64);
                *k += 1;
            }
            (*k > st).then_some(v)
        };
        let min = num(&mut k)?;
        let max = if self.s.get(k) == Some(&(',' as u32)) {
            k += 1;
            num(&mut k).unwrap_or(u64::MAX)
        } else {
            min
        };
        (self.s.get(k) == Some(&('}' as u32))).then_some((min, max, k + 1 - self.i))
    }

    fn quantifier(&mut self, atom: Node, caps_before: u32) -> Result<Node, CompileError> {
        let (min, max) = match self.peek() {
            Some(0x2A) => (0, u64::MAX),
            Some(0x2B) => (1, u64::MAX),
            Some(0x3F) => (0, 1),
            Some(0x7B) => match self.braced() {
                Some((a, b, len)) => {
                    self.i += len - 1;
                    (a, b)
                }
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        self.i += 1;
        let greedy = !self.eat('?');
        Ok(Node::Repeat { body: Box::new(atom), min, max, greedy, caps: (caps_before + 1, self.next_cap - caps_before) })
    }

    /// A term: the node and whether a quantifier may follow.
    fn term(&mut self) -> Result<(Node, bool), CompileError> {
        let c = self.peek().unwrap();
        self.i += 1;
        Ok(match char::from_u32(c).unwrap_or('\0') {
            '^' => (Node::Bol, false),
            '$' => (Node::Eol, false),
            '.' => (Node::Any, true),
            '[' => (self.class()?, true),
            '(' => self.group()?,
            '\\' => {
                match self.peek().map(|c| char::from_u32(c).unwrap_or('\0')) {
                    Some('b') => {
                        self.i += 1;
                        (Node::Word(false), false)
                    }
                    Some('B') => {
                        self.i += 1;
                        (Node::Word(true), false)
                    }
                    _ => (self.atom_escape()?, true),
                }
            }
            _ => (Node::Char(c), true),
        })
    }

    fn group(&mut self) -> Result<(Node, bool), CompileError> {
        if !self.eat('?') {
            self.next_cap += 1;
            let n = self.next_cap;
            let body = self.disjunction()?;
            self.eat(')');
            return Ok((Node::Capture(n, Box::new(body)), true));
        }
        let look = |p: &mut Self, behind: bool, neg: bool| -> Result<(Node, bool), CompileError> {
            let body = p.disjunction()?;
            p.eat(')');
            // Annex B: a lookahead may be quantified without `u`/`v`.
            Ok((Node::Look { behind, neg, body: Box::new(body) }, p.b && !behind))
        };
        if self.eat('=') {
            return look(self, false, false);
        }
        if self.eat('!') {
            return look(self, false, true);
        }
        if self.eat(':') {
            let body = self.disjunction()?;
            self.eat(')');
            return Ok((body, true));
        }
        if self.peek() == Some('<' as u32) && matches!(self.at(1), Some(0x3D) | Some(0x21)) {
            self.i += 1;
            let neg = self.peek() == Some(0x21);
            self.i += 1;
            return look(self, true, neg);
        }
        if self.eat('<') {
            let name = self.group_name();
            self.next_cap += 1;
            let n = self.next_cap;
            self.names.push((name, n));
            let body = self.disjunction()?;
            self.eat(')');
            return Ok((Node::Capture(n, Box::new(body)), true));
        }
        // Modifiers: (?ims-ims:
        let (mut add, mut remove) = (0u8, 0u8);
        let mut minus = false;
        while let Some(c) = self.peek() {
            self.i += 1;
            let bit = match char::from_u32(c).unwrap_or('\0') {
                'i' => F_I,
                'm' => F_M,
                's' => F_S,
                '-' => {
                    minus = true;
                    continue;
                }
                _ => break,
            };
            if minus {
                remove |= bit;
            } else {
                add |= bit;
            }
        }
        let outer = self.icase;
        if add & F_I != 0 {
            self.icase = true;
        }
        if remove & F_I != 0 {
            self.icase = false;
        }
        let body = self.disjunction();
        self.icase = outer;
        let body = body?;
        self.eat(')');
        Ok((Node::Mods { add, remove, body: Box::new(body) }, true))
    }

    /// A GroupName after `<`, through `>`: its characters, escapes read.
    fn group_name(&mut self) -> Vec<u32> {
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            if c == '>' as u32 {
                break;
            }
            if c == '\\' as u32 {
                self.i += 1; // the `u`
                if let Some(cp) = self.unicode_escape_body(true, true) {
                    out.push(cp);
                }
                continue;
            }
            // Without `u` a character outside the BMP is two units here: one name character.
            if is_lead(c) && self.peek().is_some_and(is_trail) {
                let t = self.peek().unwrap();
                self.i += 1;
                out.push(0x10000 + ((c - 0xD800) << 10) + (t - 0xDC00));
                continue;
            }
            out.push(c);
        }
        out
    }

    /// After `\u`: XXXX (a surrogate pair of two escapes joined when `pair`), or {X...}.
    fn unicode_escape_body(&mut self, pair: bool, braces: bool) -> Option<u32> {
        if braces && self.peek() == Some('{' as u32) {
            let save = self.i;
            self.i += 1;
            let mut v: u32 = 0;
            let mut any = false;
            while let Some(d) = self.peek().and_then(hexval) {
                v = v.saturating_mul(16).saturating_add(d).min(0x110000);
                self.i += 1;
                any = true;
            }
            if any && self.eat('}') && v <= MAX_CP {
                return Some(v);
            }
            self.i = save;
            return None;
        }
        let v = self.hex_n(4)?;
        if pair && is_lead(v) && self.peek() == Some('\\' as u32) && self.at(1) == Some('u' as u32) {
            let save = self.i;
            self.i += 2;
            match self.hex_n(4) {
                Some(t) if is_trail(t) => return Some(0x10000 + ((v - 0xD800) << 10) + (t - 0xDC00)),
                _ => self.i = save,
            }
        }
        Some(v)
    }

    fn hex_n(&mut self, n: usize) -> Option<u32> {
        let mut v = 0;
        for k in 0..n {
            v = v * 16 + self.at(k).and_then(hexval)?;
        }
        self.i += n;
        Some(v)
    }

    /// After `\` outside a class.
    fn atom_escape(&mut self) -> Result<Node, CompileError> {
        let c = self.peek().unwrap_or(0);
        // Backreferences: \N, and \k<name>.
        if (0x31..=0x39).contains(&c) {
            let st = self.i;
            let mut v: u64 = 0;
            while let Some(d) = self.peek().filter(|d| (0x30..=0x39).contains(d)) {
                v = v.saturating_mul(10).saturating_add((d - 0x30) as u64);
                self.i += 1;
            }
            if !self.b || v <= self.total_caps as u64 {
                return Ok(Node::BackRef(vec![v.min(u32::MAX as u64) as u32]));
            }
            self.i = st;
        }
        if c == 'k' as u32 && self.n {
            self.i += 2; // k<
            let name = self.group_name();
            let idx = self.refs.len();
            self.refs.push(Vec::new());
            self.pending.push((idx, name));
            return Ok(Node::BackRef(vec![u32::MAX - idx as u32]));
        }
        if let Some(set) = self.class_escape_set()? {
            return Ok(Node::Class(Box::new(set), false));
        }
        // Annex B: `\c` not followed by a letter is a backslash; the `c` comes next.
        if c == 'c' as u32 && self.b && !self.at(1).is_some_and(|l| (l | 0x20) >= 0x61 && (l | 0x20) <= 0x7A) {
            return Ok(Node::Char('\\' as u32));
        }
        Ok(Node::Char(self.character_escape(false)))
    }

    /// \d \D \s \S \w \W \p{..} \P{..} at the cursor (after `\`).
    fn class_escape_set(&mut self) -> Result<Option<ClassVal>, CompileError> {
        let Some(c) = self.peek().and_then(char::from_u32) else { return Ok(None) };
        let ext = self.icase && (self.u || self.v);
        let w = || if ext { word().union(&Ranges(vec![(0x17F, 0x17F), (0x212A, 0x212A)])) } else { word() };
        let r = match c {
            'd' => digits(),
            'D' => self.fold(digits()).complement(MAX_CP),
            's' => space().union(&line_terminators()),
            'S' => self.fold(space().union(&line_terminators())).complement(MAX_CP),
            'w' => w(),
            'W' => self.fold(w()).complement(MAX_CP),
            'p' | 'P' if self.u || self.v => {
                self.i += 1;
                let start = self.i + 1;
                while self.peek().is_some_and(|x| x != '}' as u32) {
                    self.i += 1;
                }
                let text: String = self.s[start..self.i].iter().filter_map(|&x| char::from_u32(x)).collect();
                self.i += 1;
                let val = crate::regex_props::property(&text).ok_or_else(|| {
                    CompileError::Unsupported(format!("Unicode property \\p{{{text}}} (the tables are not there yet)"))
                })?;
                // MaybeSimpleCaseFolding (22.2.2.9) folds only with `v`; with `u` the complement is
                // of the property itself, and case is matched as for any class.
                return Ok(Some(if c == 'P' {
                    let set = if self.v { self.fold(val.chars) } else { val.chars };
                    ClassVal::of(set.complement(MAX_CP))
                } else {
                    val
                }));
            }
            _ => return Ok(None),
        };
        self.i += 1;
        Ok(Some(ClassVal::of(r)))
    }

    /// A CharacterEscape (or Annex B's octal and identity escapes) after `\`: its character.
    fn character_escape(&mut self, in_class: bool) -> u32 {
        let c = self.peek().unwrap_or(0);
        self.i += 1;
        let ch = char::from_u32(c).unwrap_or('\0');
        match ch {
            'f' => 0x0C,
            'n' => 0x0A,
            'r' => 0x0D,
            't' => 0x09,
            'v' => 0x0B,
            'c' => {
                if let Some(l) = self.peek() {
                    let letter = (l | 0x20) >= 0x61 && (l | 0x20) <= 0x7A;
                    let b_extra = in_class && self.b && ((0x30..=0x39).contains(&l) || l == '_' as u32);
                    if letter || b_extra {
                        self.i += 1;
                        return l % 32;
                    }
                }
                // Annex B in a class: `\c` alone is a backslash, the `c` read next.
                self.i -= 1;
                '\\' as u32
            }
            '0' if !self.peek().is_some_and(|d| (0x30..=0x39).contains(&d)) => 0,
            '0'..='7' if self.b => {
                // LegacyOctalEscapeSequence: as many octal digits as make a value below 256.
                let mut v = c - 0x30;
                for _ in 0..2 {
                    match self.peek() {
                        Some(d) if (0x30..=0x37).contains(&d) && v * 8 + (d - 0x30) < 256 => {
                            v = v * 8 + (d - 0x30);
                            self.i += 1;
                        }
                        _ => break,
                    }
                }
                v
            }
            'x' => match self.hex_n(2) {
                Some(v) => v,
                None => c,
            },
            'u' => match self.unicode_escape_body(self.u || self.v, self.u || self.v) {
                Some(v) => v,
                None => c,
            },
            _ => c,
        }
    }

    // -------------------------------------------------------------------- classes

    fn class(&mut self) -> Result<Node, CompileError> {
        let negate = self.eat('^');
        if self.v {
            let val = self.class_set_expression()?;
            self.eat(']');
            if negate {
                return Ok(Node::Class(Box::new(ClassVal::of(val.chars)), true));
            }
            return Ok(Node::Class(Box::new(val), false));
        }
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        let mut sets: Vec<Ranges> = Vec::new();
        while let Some(c) = self.peek() {
            if c == ']' as u32 {
                self.i += 1;
                break;
            }
            let a = self.class_atom()?;
            if self.peek() == Some('-' as u32) && self.at(1).is_some_and(|x| x != ']' as u32) {
                let save = self.i;
                self.i += 1;
                let b = self.class_atom()?;
                match (&a, &b) {
                    (Atom::C(x), Atom::C(y)) => {
                        ranges.push((*x, *y));
                        continue;
                    }
                    _ => {
                        // Annex B: a class escape at either end makes no range: both and `-`.
                        let _ = save;
                        ranges.push(('-' as u32, '-' as u32));
                        for at in [a, b] {
                            match at {
                                Atom::C(x) => ranges.push((x, x)),
                                Atom::S(r) => sets.push(r),
                            }
                        }
                        continue;
                    }
                }
            }
            match a {
                Atom::C(x) => ranges.push((x, x)),
                Atom::S(r) => sets.push(r),
            }
        }
        let mut r = Ranges::from_unsorted(ranges);
        for s in sets {
            r = r.union(&s);
        }
        Ok(Node::Class(Box::new(ClassVal::of(r)), negate))
    }

    fn class_atom(&mut self) -> Result<Atom, CompileError> {
        let c = self.peek().unwrap_or(0);
        self.i += 1;
        if c != '\\' as u32 {
            return Ok(Atom::C(c));
        }
        let e = self.peek().unwrap_or(0);
        if e == 'b' as u32 {
            self.i += 1;
            return Ok(Atom::C(8));
        }
        if e == '-' as u32 && (self.u || self.v) {
            self.i += 1;
            return Ok(Atom::C('-' as u32));
        }
        if let Some(set) = self.class_escape_set()? {
            return Ok(Atom::S(set.chars));
        }
        // Annex B: \8 and \9 are themselves; other digits octal (character_escape).
        Ok(Atom::C(self.character_escape(true)))
    }

    /// ClassSetExpression (the `v` flag), through the closing `]` (left to the caller).
    fn class_set_expression(&mut self) -> Result<ClassVal, CompileError> {
        if self.peek() == Some(']' as u32) {
            return Ok(ClassVal::default());
        }
        let first = self.class_set_operand(true)?;
        let op = |p: &Self| -> Option<u8> {
            match (p.peek(), p.at(1)) {
                (Some(0x26), Some(0x26)) => Some(b'&'),
                (Some(0x2D), Some(0x2D)) => Some(b'-'),
                _ => None,
            }
        };
        if let Some(o) = op(self) {
            let mut acc = first;
            while op(self) == Some(o) {
                self.i += 2;
                let next = self.class_set_operand(false)?;
                let (a, b) = (self.fold_val(acc), self.fold_val(next));
                acc = if o == b'&' { a.intersect(&b) } else { a.subtract(&b) };
            }
            return Ok(acc);
        }
        let mut acc = first;
        while self.peek().is_some_and(|c| c != ']' as u32) {
            let next = self.class_set_operand(true)?;
            acc = acc.union(next);
        }
        Ok(acc)
    }

    /// One operand: a nested class, \q{...}, an escape set, a character, or (`range`) a range.
    fn class_set_operand(&mut self, range: bool) -> Result<ClassVal, CompileError> {
        let c = self.peek().unwrap_or(0);
        if c == '[' as u32 {
            self.i += 1;
            let negate = self.eat('^');
            let inner = self.class_set_expression()?;
            self.eat(']');
            return Ok(if negate { ClassVal::of(self.fold(inner.chars).complement(MAX_CP)) } else { inner });
        }
        if c == '\\' as u32 && self.at(1) == Some('q' as u32) {
            self.i += 3; // \q{
            let mut val = ClassVal::default();
            let mut cur: Vec<u32> = Vec::new();
            loop {
                match self.peek() {
                    None => break,
                    Some(0x7D) => {
                        self.i += 1;
                        push_string(&mut val, std::mem::take(&mut cur));
                        break;
                    }
                    Some(0x7C) => {
                        self.i += 1;
                        push_string(&mut val, std::mem::take(&mut cur));
                    }
                    Some(0x5C) => {
                        self.i += 1;
                        cur.push(self.class_set_escape_char());
                    }
                    Some(x) => {
                        self.i += 1;
                        cur.push(x);
                    }
                }
            }
            return Ok(val);
        }
        if c == '\\' as u32 {
            let save = self.i;
            self.i += 1;
            if let Some(set) = self.class_escape_set()? {
                return Ok(set);
            }
            self.i = save;
        }
        let a = self.class_set_char();
        if range && self.peek() == Some('-' as u32) && self.at(1) != Some('-' as u32) {
            self.i += 1;
            let b = self.class_set_char();
            return Ok(ClassVal::of(Ranges::from_unsorted(vec![(a, b)])));
        }
        Ok(ClassVal::of(Ranges::single(a)))
    }

    fn fold_val(&self, mut v: ClassVal) -> ClassVal {
        v.chars = self.fold(v.chars);
        if self.icase {
            for s in v.strings.iter_mut() {
                for c in s.iter_mut() {
                    *c = simple_fold(*c);
                }
            }
        }
        v
    }

    fn class_set_char(&mut self) -> u32 {
        let c = self.peek().unwrap_or(0);
        self.i += 1;
        if c == '\\' as u32 {
            return self.class_set_escape_char();
        }
        c
    }

    /// After `\` in a `v` class: \b, a reserved punctuator, or a CharacterEscape.
    fn class_set_escape_char(&mut self) -> u32 {
        let c = self.peek().unwrap_or(0);
        if c == 'b' as u32 {
            self.i += 1;
            return 8;
        }
        if "&-!#%,:;<=>@`~".contains(char::from_u32(c).unwrap_or('\0')) {
            self.i += 1;
            return c;
        }
        self.character_escape(true)
    }
}

enum Atom {
    C(u32),
    S(Ranges),
}

fn push_string(val: &mut ClassVal, s: Vec<u32>) {
    if s.len() == 1 {
        val.chars = val.chars.union(&Ranges::single(s[0]));
    } else if !val.strings.contains(&s) {
        val.strings.push(s);
    }
}

// ------------------------------------------------------------------------ instructions

#[derive(Clone, Copy, Debug)]
enum Single {
    Char(u32, bool),
    Set(u32, bool),
    Any(bool),
}

#[derive(Clone, Debug)]
enum Inst {
    One { m: Single, back: bool },
    Split(u32, u32),
    Jmp(u32),
    Open { n: u32 },
    Close { n: u32, back: bool },
    Reset { from: u32, to: u32 },
    Bol(bool),
    Eol(bool),
    Word { neg: bool, ext: bool },
    BackRef { groups: u32, icase: bool, back: bool },
    LookStart { neg: bool, slot: u32, cont: u32 },
    LookEnd { neg: bool, slot: u32 },
    LoopInit(u32),
    LoopTest { r: u32, min: u64, max: u64, greedy: bool, exit: u32 },
    LoopBody(u32),
    LoopEnd { r: u32, pr: u32, min: u64, head: u32 },
    /// A single character repeated (no captures inside), forward.
    Star { m: Single, min: u64, max: u64, greedy: bool },
    Match,
}

/// A compiled regular expression.
#[derive(Debug)]
pub struct Regex {
    prog: Vec<Inst>,
    sets: Vec<(Ranges, bool)>,
    /// Groups a backreference may name (several for a duplicated name).
    ref_groups: Vec<Vec<u32>>,
    /// Capturing groups, not counting the whole match.
    pub captures: u32,
    /// Each group name in order, with the groups it names.
    pub names: Vec<(Vec<u32>, Vec<u32>)>,
    /// For each group, its name if it has one.
    pub group_name: Vec<Option<usize>>,
    regs: u32,
    looks: u32,
    pub flags: Flags,
}

struct Compiler {
    prog: Vec<Inst>,
    sets: Vec<(Ranges, bool)>,
    regs: u32,
    looks: u32,
    unicode: bool,
    v: bool,
    ref_groups: Vec<Vec<u32>>,
    refs: Vec<Vec<u32>>,
}

#[derive(Clone, Copy)]
struct Ctx {
    i: bool,
    m: bool,
    s: bool,
    back: bool,
}

impl Compiler {
    fn emit(&mut self, i: Inst) -> u32 {
        self.prog.push(i);
        (self.prog.len() - 1) as u32
    }
    fn here(&self) -> u32 {
        self.prog.len() as u32
    }
    fn set(&mut self, r: Ranges, icase: bool) -> u32 {
        let r = if icase { close(&r, self.unicode) } else { r };
        self.sets.push((r, false));
        (self.sets.len() - 1) as u32
    }

    fn single(&mut self, n: &Node, cx: Ctx) -> Option<Single> {
        Some(match n {
            Node::Char(c) => Single::Char(if cx.i { canonicalize(*c, self.unicode) } else { *c }, cx.i),
            Node::Any => Single::Any(cx.s),
            Node::Class(val, neg) if val.strings.is_empty() => {
                let r = self.class_ranges(&val.chars, cx);
                Single::Set(self.set(r, cx.i), *neg)
            }
            _ => return None,
        })
    }

    /// A class's characters as matched: without `u`/`v` the class is over code units, so a
    /// character outside the BMP in it is never matched alone.
    fn class_ranges(&self, r: &Ranges, _cx: Ctx) -> Ranges {
        r.clone()
    }

    fn node(&mut self, n: &Node, cx: Ctx) {
        match n {
            Node::Empty => {}
            Node::Char(_) | Node::Any => {
                let m = self.single(n, cx).unwrap();
                self.emit(Inst::One { m, back: cx.back });
            }
            Node::Class(val, neg) => {
                if val.strings.is_empty() {
                    let m = self.single(n, cx).unwrap();
                    self.emit(Inst::One { m, back: cx.back });
                    return;
                }
                // Strings first, longest first (22.2.2.7.x CompileAtom for a class of strings).
                let mut strings = val.strings.clone();
                strings.sort_by_key(|s| std::cmp::Reverse(s.len()));
                let mut alts: Vec<Node> =
                    strings.iter().map(|s| Node::Seq(s.iter().map(|&c| Node::Char(c)).collect())).collect();
                alts.push(Node::Class(Box::new(ClassVal::of(val.chars.clone())), *neg));
                self.node(&Node::Alt(alts), cx);
            }
            Node::Seq(v) => {
                if cx.back {
                    for x in v.iter().rev() {
                        self.node(x, cx);
                    }
                } else {
                    for x in v {
                        self.node(x, cx);
                    }
                }
            }
            Node::Alt(v) => {
                let mut jumps = Vec::new();
                for (k, x) in v.iter().enumerate() {
                    if k + 1 < v.len() {
                        let split = self.emit(Inst::Split(0, 0));
                        self.node(x, cx);
                        jumps.push(self.emit(Inst::Jmp(0)));
                        let next = self.here();
                        self.prog[split as usize] = Inst::Split(split + 1, next);
                    } else {
                        self.node(x, cx);
                    }
                }
                let end = self.here();
                for j in jumps {
                    self.prog[j as usize] = Inst::Jmp(end);
                }
            }
            Node::Capture(k, body) => {
                self.emit(Inst::Open { n: *k });
                self.node(body, cx);
                self.emit(Inst::Close { n: *k, back: cx.back });
            }
            Node::Look { behind, neg, body } => {
                let slot = self.looks;
                self.looks += 1;
                let start = self.emit(Inst::LookStart { neg: *neg, slot, cont: 0 });
                self.node(body, Ctx { back: *behind, ..cx });
                self.emit(Inst::LookEnd { neg: *neg, slot });
                let cont = self.here();
                self.prog[start as usize] = Inst::LookStart { neg: *neg, slot, cont };
            }
            Node::BackRef(g) => {
                let groups = g
                    .iter()
                    .flat_map(|&x| if x > u32::MAX / 2 { self.refs[(u32::MAX - x) as usize].clone() } else { vec![x] })
                    .collect();
                self.ref_groups.push(groups);
                let groups = (self.ref_groups.len() - 1) as u32;
                self.emit(Inst::BackRef { groups, icase: cx.i, back: cx.back });
            }
            Node::Bol => {
                self.emit(Inst::Bol(cx.m));
            }
            Node::Eol => {
                self.emit(Inst::Eol(cx.m));
            }
            Node::Word(neg) => {
                self.emit(Inst::Word { neg: *neg, ext: cx.i && (self.unicode || self.v) });
            }
            Node::Mods { add, remove, body } => {
                let mut c = cx;
                if add & F_I != 0 {
                    c.i = true;
                }
                if remove & F_I != 0 {
                    c.i = false;
                }
                if add & F_M != 0 {
                    c.m = true;
                }
                if remove & F_M != 0 {
                    c.m = false;
                }
                if add & F_S != 0 {
                    c.s = true;
                }
                if remove & F_S != 0 {
                    c.s = false;
                }
                self.node(body, c);
            }
            Node::Repeat { body, min, max, greedy, caps } => {
                if *max == 0 {
                    return;
                }
                if !cx.back && caps.1 == 0 {
                    if let Some(m) = self.single(body, cx) {
                        self.emit(Inst::Star { m, min: *min, max: *max, greedy: *greedy });
                        return;
                    }
                }
                let r = self.regs;
                let pr = self.regs + 1;
                self.regs += 2;
                self.emit(Inst::LoopInit(r));
                let head = self.emit(Inst::LoopTest { r, min: *min, max: *max, greedy: *greedy, exit: 0 });
                self.emit(Inst::LoopBody(pr));
                if caps.1 > 0 {
                    self.emit(Inst::Reset { from: caps.0, to: caps.0 + caps.1 });
                }
                self.node(body, cx);
                self.emit(Inst::LoopEnd { r, pr, min: *min, head });
                let exit = self.here();
                self.prog[head as usize] = Inst::LoopTest { r, min: *min, max: *max, greedy: *greedy, exit };
            }
        }
    }
}

/// Compiles a pattern (UTF-16, as a RegExp's source) with its flags. `annex_b`: the web's
/// grammar for patterns without `u`/`v`.
pub fn compile(units: &[u16], flags: &str, annex_b: bool) -> Result<Regex, CompileError> {
    crate::regexp::validate_pattern(units, flags, annex_b).map_err(CompileError::Syntax)?;
    let f = Flags::parse(flags).ok_or_else(|| CompileError::Syntax("invalid flags".into()))?;
    let unicode = f.u || f.v;
    let s = crate::regexp::pattern_chars(units, unicode);
    let (total, named) = prescan(&s, f.v);
    let mut p = Parser {
        s: &s,
        i: 0,
        u: f.u,
        v: f.v,
        b: annex_b && !unicode,
        n: !annex_b || unicode || named,
        total_caps: total,
        next_cap: 0,
        names: Vec::new(),
        pending: Vec::new(),
        refs: Vec::new(),
        icase: f.i,
    };
    let tree = p.disjunction()?;
    // Names: each in order of its first group, with every group it names.
    let mut names: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
    let mut group_name = vec![None; total as usize + 1];
    for (name, g) in &p.names {
        let k = match names.iter().position(|(n, _)| n == name) {
            Some(k) => k,
            None => {
                names.push((name.clone(), Vec::new()));
                names.len() - 1
            }
        };
        names[k].1.push(*g);
        group_name[*g as usize] = Some(k);
    }
    let mut refs = std::mem::take(&mut p.refs);
    for (idx, name) in &p.pending {
        if let Some((_, gs)) = names.iter().find(|(n, _)| n == name) {
            refs[*idx] = gs.clone();
        }
    }
    let mut c = Compiler {
        prog: Vec::new(),
        sets: Vec::new(),
        regs: 0,
        looks: 0,
        unicode,
        v: f.v,
        ref_groups: Vec::new(),
        refs,
    };
    c.node(&tree, Ctx { i: f.i, m: f.m, s: f.s, back: false });
    c.emit(Inst::Match);
    Ok(Regex {
        prog: c.prog,
        sets: c.sets,
        ref_groups: c.ref_groups,
        captures: total,
        names,
        group_name,
        regs: c.regs,
        looks: c.looks,
        flags: f,
    })
}

// ------------------------------------------------------------------------ the machine

enum Bt {
    Go { pc: u32, pos: usize },
    Cap { i: u32, old: i64 },
    Reg { i: u32, old: u64 },
    Snap(Box<(Vec<i64>, Vec<u64>)>),
    Barrier { neg: bool, cont: u32, pos: usize },
    /// A greedy run of `m` from `floor` to `pos`: give back one character and go on at `pc`.
    Greedy { pc: u32, floor: usize, pos: usize },
    /// A lazy run: take one more `m` at `pos` (count so far `count`) and go on at `pc`.
    Lazy { pc: u32, pos: usize, count: u64, max: u64, m: Single },
}

/// The captures of a match: start and end of the whole match and each group, -1 when unset.
pub type Captures = Vec<i64>;

impl Regex {
    /// Tries a match starting at `start` only (sticky) or at each place from `start` on.
    /// `tick` is called now and then; when it says false the match stops with `Limit::Host`.
    pub fn exec(&self, input: &[u16], start: usize, sticky: bool, tick: &mut dyn FnMut() -> bool) -> Result<Option<Captures>, Limit> {
        self.exec_limited(Text::Utf16(input), start, sticky, MAX_STEPS, tick)
    }

    /// `exec` with at most `max_steps` steps.
    pub fn exec_limited(
        &self,
        input: Text<'_>,
        start: usize,
        sticky: bool,
        max_steps: u64,
        tick: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Captures>, Limit> {
        let unicode = self.flags.u || self.flags.v;
        let mut m = Machine {
            re: self,
            input,
            unicode,
            caps: vec![-1; 2 * (self.captures as usize + 1)],
            tmp: vec![-1; self.captures as usize + 1],
            regs: vec![0; (self.regs + 2 * self.looks) as usize],
            bt: Vec::new(),
            bytes: 0,
            steps: 0,
            max_steps,
        };
        let mut s = start;
        if unicode && s > 0 && s < input.len() && is_trail(input.at(s) as u32) && is_lead(input.at(s - 1) as u32) {
            s -= 1;
        }
        while s <= input.len() {
            if m.run(s, tick)? {
                m.caps[0] = s as i64;
                return Ok(Some(m.caps));
            }
            if sticky {
                break;
            }
            m.steps += 1;
            s += if unicode && s + 1 < input.len() && is_lead(input.at(s) as u32) && is_trail(input.at(s + 1) as u32) { 2 } else { 1 };
        }
        Ok(None)
    }
}

/// The string a match reads: a JS string's units as the heap keeps them, never copied.
#[derive(Clone, Copy)]
pub enum Text<'a> {
    Latin1(&'a [u8]),
    Utf16(&'a [u16]),
}

impl Text<'_> {
    pub fn len(&self) -> usize {
        match self {
            Text::Latin1(b) => b.len(),
            Text::Utf16(u) => u.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The unit at `i` (which must be in range).
    pub fn at(&self, i: usize) -> u16 {
        match self {
            Text::Latin1(b) => b[i] as u16,
            Text::Utf16(u) => u[i],
        }
    }

    pub fn get(&self, i: usize) -> Option<u16> {
        (i < self.len()).then(|| self.at(i))
    }
}

struct Machine<'a> {
    re: &'a Regex,
    input: Text<'a>,
    unicode: bool,
    caps: Vec<i64>,
    tmp: Vec<i64>,
    regs: Vec<u64>,
    bt: Vec<Bt>,
    bytes: usize,
    steps: u64,
    max_steps: u64,
}

const BT_BYTES: usize = std::mem::size_of::<Bt>();

impl Machine<'_> {
    /// The character at `pos` going forward: it and its length.
    fn next(&self, pos: usize) -> Option<(u32, usize)> {
        let c = self.input.get(pos)? as u32;
        if self.unicode && is_lead(c) {
            if let Some(t) = self.input.get(pos + 1) {
                if is_trail(t as u32) {
                    return Some((0x10000 + ((c - 0xD800) << 10) + (t as u32 - 0xDC00), 2));
                }
            }
        }
        Some((c, 1))
    }

    /// The character before `pos`: it and its length.
    fn prev(&self, pos: usize) -> Option<(u32, usize)> {
        if pos == 0 {
            return None;
        }
        let c = self.input.at(pos - 1) as u32;
        if self.unicode && is_trail(c) && pos >= 2 {
            let l = self.input.at(pos - 2) as u32;
            if is_lead(l) {
                return Some((0x10000 + ((l - 0xD800) << 10) + (c - 0xDC00), 2));
            }
        }
        Some((c, 1))
    }

    fn matches(&self, m: Single, c: u32) -> bool {
        match m {
            Single::Char(x, icase) => {
                if icase {
                    canonicalize(c, self.unicode) == x
                } else {
                    c == x
                }
            }
            Single::Any(dotall) => dotall || !matches!(c, 0x0A | 0x0D | 0x2028 | 0x2029),
            Single::Set(k, neg) => self.re.sets[k as usize].0.contains(c) != neg,
        }
    }

    fn push(&mut self, b: Bt) -> Result<(), Limit> {
        self.bytes += BT_BYTES;
        if let Bt::Snap(s) = &b {
            self.bytes += s.0.len() * 8 + s.1.len() * 8;
        }
        if self.bytes > MAX_STACK_BYTES {
            return Err(Limit::Memory);
        }
        self.bt.push(b);
        Ok(())
    }

    fn pop(&mut self) -> Option<Bt> {
        let b = self.bt.pop()?;
        self.bytes -= BT_BYTES;
        if let Bt::Snap(s) = &b {
            self.bytes -= s.0.len() * 8 + s.1.len() * 8;
        }
        Some(b)
    }

    fn set_cap(&mut self, i: u32, v: i64) -> Result<(), Limit> {
        let old = self.caps[i as usize];
        if old != v {
            self.push(Bt::Cap { i, old })?;
            self.caps[i as usize] = v;
        }
        Ok(())
    }

    fn set_reg(&mut self, i: u32, v: u64) -> Result<(), Limit> {
        let old = self.regs[i as usize];
        self.push(Bt::Reg { i, old })?;
        self.regs[i as usize] = v;
        Ok(())
    }

    /// Word characters (22.2.2.9.3 IsWordChar), with ſ and K when `ext` (u/v and i).
    fn is_word(&self, pos: isize, ext: bool) -> bool {
        if pos < 0 || pos as usize >= self.input.len() {
            return false;
        }
        let c = self.input.at(pos as usize) as u32;
        matches!(c, 0x30..=0x39 | 0x41..=0x5A | 0x5F | 0x61..=0x7A) || (ext && (c == 0x17F || c == 0x212A))
    }

    /// Runs from `start`: true when it matched (caps[1] the end).
    fn run(&mut self, start: usize, tick: &mut dyn FnMut() -> bool) -> Result<bool, Limit> {
        for c in self.caps.iter_mut() {
            *c = -1;
        }
        for c in self.tmp.iter_mut() {
            *c = -1;
        }
        self.bt.clear();
        self.bytes = 0;
        let re: &Regex = self.re;
        let prog = &re.prog;
        let mut pc: u32 = 0;
        let mut pos = start;
        loop {
            self.steps += 1;
            if self.steps & 0xFFFF == 0 {
                if self.steps > self.max_steps {
                    return Err(Limit::Steps);
                }
                if !tick() {
                    return Err(Limit::Host);
                }
            }
            let ok = match &prog[pc as usize] {
                Inst::Match => {
                    self.caps[1] = pos as i64;
                    return Ok(true);
                }
                Inst::One { m, back } => {
                    let r = if *back { self.prev(pos) } else { self.next(pos) };
                    match r {
                        Some((c, len)) if self.matches(*m, c) => {
                            pos = if *back { pos - len } else { pos + len };
                            true
                        }
                        _ => false,
                    }
                }
                Inst::Split(x, y) => {
                    self.push(Bt::Go { pc: *y, pos })?;
                    pc = *x;
                    continue;
                }
                Inst::Jmp(x) => {
                    pc = *x;
                    continue;
                }
                Inst::Open { n } => {
                    let old = self.tmp[*n as usize];
                    self.push(Bt::Cap { i: u32::MAX - *n, old })?;
                    self.tmp[*n as usize] = pos as i64;
                    true
                }
                Inst::Close { n, back } => {
                    let t = self.tmp[*n as usize];
                    let (a, b) = if *back { (pos as i64, t) } else { (t, pos as i64) };
                    self.set_cap(2 * *n, a)?;
                    self.set_cap(2 * *n + 1, b)?;
                    true
                }
                Inst::Reset { from, to } => {
                    for g in *from..*to {
                        self.set_cap(2 * g, -1)?;
                        self.set_cap(2 * g + 1, -1)?;
                    }
                    true
                }
                Inst::Bol(multi) => {
                    pos == 0 || (*multi && matches!(self.input.at(pos - 1), 0x0A | 0x0D | 0x2028 | 0x2029))
                }
                Inst::Eol(multi) => {
                    pos == self.input.len() || (*multi && matches!(self.input.at(pos), 0x0A | 0x0D | 0x2028 | 0x2029))
                }
                Inst::Word { neg, ext } => {
                    let a = self.is_word(pos as isize - 1, *ext);
                    let b = self.is_word(pos as isize, *ext);
                    (a != b) != *neg
                }
                Inst::BackRef { groups, icase, back } => {
                    // The group of the name that took part (at most one of a duplicated name).
                    let gs = &self.re.ref_groups[*groups as usize];
                    let range = gs.iter().find_map(|&g| {
                        let (a, b) = (*self.caps.get(2 * g as usize)?, *self.caps.get(2 * g as usize + 1)?);
                        (a >= 0 && b >= 0).then_some((a as usize, b as usize))
                    });
                    match range {
                        None => true,
                        Some((a, b)) => match self.backref(a, b, pos, *icase, *back) {
                            Some(p) => {
                                pos = p;
                                true
                            }
                            None => false,
                        },
                    }
                }
                Inst::LookStart { neg, slot, cont } => {
                    let snap = Box::new((
                        self.caps.iter().copied().chain(self.tmp.iter().copied()).collect::<Vec<i64>>(),
                        self.regs.clone(),
                    ));
                    self.push(Bt::Snap(snap))?;
                    let base = self.re.regs + 2 * *slot;
                    self.regs[base as usize] = self.bt.len() as u64;
                    self.regs[base as usize + 1] = pos as u64;
                    self.push(Bt::Barrier { neg: *neg, cont: *cont, pos })?;
                    true
                }
                Inst::LookEnd { neg, slot } => {
                    let base = (self.re.regs + 2 * *slot) as usize;
                    let at = self.regs[base] as usize;
                    let saved = self.regs[base + 1] as usize;
                    while self.bt.len() > at {
                        self.pop();
                    }
                    if *neg {
                        // The body matched: the negative lookaround fails.
                        false
                    } else {
                        pos = saved;
                        true
                    }
                }
                Inst::LoopInit(r) => {
                    self.set_reg(*r, 0)?;
                    true
                }
                Inst::LoopTest { r, min, max, greedy, exit } => {
                    let n = self.regs[*r as usize];
                    if n < *min {
                        pc += 1;
                        continue;
                    }
                    if n >= *max {
                        pc = *exit;
                        continue;
                    }
                    if *greedy {
                        self.push(Bt::Go { pc: *exit, pos })?;
                        pc += 1;
                    } else {
                        self.push(Bt::Go { pc: pc + 1, pos })?;
                        pc = *exit;
                    }
                    continue;
                }
                Inst::LoopBody(pr) => {
                    self.set_reg(*pr, pos as u64)?;
                    true
                }
                Inst::LoopEnd { r, pr, min, head } => {
                    let n = self.regs[*r as usize];
                    if n >= *min && self.regs[*pr as usize] == pos as u64 {
                        false
                    } else {
                        self.set_reg(*r, n + 1)?;
                        pc = *head;
                        continue;
                    }
                }
                Inst::Star { m, min, max, greedy } => {
                    let (m, min, max, greedy) = (*m, *min, *max, *greedy);
                    let mut n = 0u64;
                    let mut p = pos;
                    let mut ok = true;
                    while n < min {
                        match self.next(p) {
                            Some((c, len)) if self.matches(m, c) => {
                                p += len;
                                n += 1;
                            }
                            _ => {
                                ok = false;
                                break;
                            }
                        }
                        self.steps += 1;
                    }
                    if ok {
                        if greedy {
                            let floor = p;
                            while n < max {
                                match self.next(p) {
                                    Some((c, len)) if self.matches(m, c) => {
                                        p += len;
                                        n += 1;
                                    }
                                    _ => break,
                                }
                                self.steps += 1;
                            }
                            if p > floor {
                                self.push(Bt::Greedy { pc: pc + 1, floor, pos: p })?;
                            }
                        } else if n < max {
                            self.push(Bt::Lazy { pc: pc + 1, pos: p, count: n, max, m })?;
                        }
                        pos = p;
                    }
                    ok
                }
            };
            if ok {
                pc += 1;
                continue;
            }
            // Backtrack: the latest choice left.
            loop {
                let Some(b) = self.pop() else { return Ok(false) };
                match b {
                    Bt::Go { pc: p, pos: q } => {
                        pc = p;
                        pos = q;
                        break;
                    }
                    Bt::Cap { i, old } => {
                        if i > u32::MAX / 2 {
                            self.tmp[(u32::MAX - i) as usize] = old;
                        } else {
                            self.caps[i as usize] = old;
                        }
                    }
                    Bt::Reg { i, old } => self.regs[i as usize] = old,
                    Bt::Snap(s) => {
                        let nc = self.caps.len();
                        self.caps.copy_from_slice(&s.0[..nc]);
                        self.tmp.copy_from_slice(&s.0[nc..]);
                        self.regs.copy_from_slice(&s.1);
                    }
                    Bt::Barrier { neg, cont, pos: q } => {
                        if neg {
                            // The body failed: the negative lookaround holds, captures as before.
                            if let Some(Bt::Snap(s)) = self.pop() {
                                let nc = self.caps.len();
                                self.caps.copy_from_slice(&s.0[..nc]);
                                self.tmp.copy_from_slice(&s.0[nc..]);
                                self.regs.copy_from_slice(&s.1);
                            }
                            pc = cont;
                            pos = q;
                            break;
                        }
                    }
                    Bt::Greedy { pc: p, floor, pos: q } => {
                        let (_, len) = self.prev(q).unwrap_or((0, 1));
                        // A pair is given back whole only when both its halves were taken here.
                        let len = if len == 2 && q - 2 < floor { 1 } else { len };
                        let np = q - len;
                        if np > floor {
                            self.push(Bt::Greedy { pc: p, floor, pos: np })?;
                        }
                        pc = p;
                        pos = np;
                        break;
                    }
                    Bt::Lazy { pc: p, pos: q, count, max, m } => match self.next(q) {
                        Some((c, len)) if self.matches(m, c) => {
                            if count + 1 < max {
                                self.push(Bt::Lazy { pc: p, pos: q + len, count: count + 1, max, m })?;
                            }
                            pc = p;
                            pos = q + len;
                            break;
                        }
                        _ => {}
                    },
                }
            }
        }
    }

    /// BackreferenceMatcher (22.2.2.7.2): the text of the group again at `pos`; the new place.
    fn backref(&self, a: usize, b: usize, pos: usize, icase: bool, back: bool) -> Option<usize> {
        let len = b - a;
        let (from, to) = if back {
            if pos < len {
                return None;
            }
            (pos - len, pos)
        } else {
            if pos + len > self.input.len() {
                return None;
            }
            (pos, pos + len)
        };
        let same = if !icase {
            (0..len).all(|k| self.input.at(a + k) == self.input.at(from + k))
        } else {
            chars_of(self.input, a, b, self.unicode)
                .map(|c| canonicalize(c, self.unicode))
                .eq(chars_of(self.input, from, to, self.unicode).map(|c| canonicalize(c, self.unicode)))
        };
        same.then_some(if back { from } else { to })
    }
}

/// The characters of `s[from..to]`.
fn chars_of(s: Text<'_>, from: usize, to: usize, unicode: bool) -> impl Iterator<Item = u32> + '_ {
    let mut i = from;
    std::iter::from_fn(move || {
        if i >= to {
            return None;
        }
        let c = s.at(i) as u32;
        if unicode && is_lead(c) && i + 1 < to && is_trail(s.at(i + 1) as u32) {
            let t = s.at(i + 1) as u32;
            i += 2;
            return Some(0x10000 + ((c - 0xD800) << 10) + (t - 0xDC00));
        }
        i += 1;
        Some(c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(p: &str, f: &str, s: &str) -> Option<Vec<i64>> {
        let re = compile(&p.encode_utf16().collect::<Vec<_>>(), f, true).unwrap();
        let input: Vec<u16> = s.encode_utf16().collect();
        re.exec(&input, 0, false, &mut || true).unwrap()
    }

    #[test]
    fn basics() {
        assert_eq!(m("b+", "", "abbbc"), Some(vec![1, 4]));
        assert_eq!(m("(a)|b", "", "b"), Some(vec![0, 1, -1, -1]));
        assert_eq!(m("(z)((a+)?(b+)?(c))*", "", "zaacbbbcac"), Some(vec![0, 10, 0, 1, 8, 10, 8, 9, -1, -1, 9, 10]));
        assert_eq!(m("(a*)*", "", "b"), Some(vec![0, 0, -1, -1]));
        assert_eq!(m("(a*)b\\1+", "", "baaaac"), Some(vec![0, 1, 0, 0]));
        assert_eq!(m("(?=(a+))a*b\\1", "", "baaabac"), Some(vec![3, 6, 3, 4]));
        assert_eq!(m("(.*?)a(?!(a+)b\\2c)\\2(.*)", "", "baaabaac"), Some(vec![0, 8, 0, 2, -1, -1, 3, 8]));
        assert_eq!(m("(?<=\\$)\\d+", "", "cost $42"), Some(vec![6, 8]));
        assert_eq!(m("(?<=(\\d)(\\d))x", "", "12x"), Some(vec![2, 3, 0, 1, 1, 2]));
        assert_eq!(m("[^a-c]", "i", "ABCd"), Some(vec![3, 4]));
        assert_eq!(m("\\u{1F600}", "u", "x\u{1F600}"), Some(vec![1, 3]));
        assert_eq!(m("^.$", "u", "\u{1F600}"), Some(vec![0, 2]));
        assert_eq!(m("^.$", "", "\u{1F600}"), None);
        assert_eq!(m("(?<n>a)\\k<n>", "", "aa"), Some(vec![0, 2, 0, 1]));
        assert_eq!(m("[\\q{abc|d}x]", "v", "abc"), Some(vec![0, 3]));
        assert_eq!(m("(?i:a)b", "", "Ab"), Some(vec![0, 2]));
        assert_eq!(m("a{2,3}?", "", "aaaa"), Some(vec![0, 2]));
    }

    #[test]
    fn limits() {
        // Catastrophic backtracking ends with Limit, not a hang.
        let re = compile(&"(a+)+b".encode_utf16().collect::<Vec<_>>(), "", true).unwrap();
        let input: Vec<u16> = "a".repeat(40).encode_utf16().collect();
        let mut ticks = 0;
        let r = re.exec(&input, 0, false, &mut || {
            ticks += 1;
            ticks < 20
        });
        assert_eq!(r.err(), Some(Limit::Host));
        // A long greedy run takes no stack per character.
        let re = compile(&".*x".encode_utf16().collect::<Vec<_>>(), "", true).unwrap();
        let input: Vec<u16> = "a".repeat(1_000_000).encode_utf16().collect();
        assert_eq!(re.exec(&input, 0, true, &mut || true).unwrap(), None);
    }
}
