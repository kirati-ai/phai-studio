//! Early errors of regular expression literals.
//!
//! ECMA-262 13.2.7.2 (Static Semantics: IsValidRegularExpressionLiteral), 22.2.1 (Patterns),
//! 22.2.1.1 (Static Semantics: Early Errors), 22.2.2.9 (UnicodeMatchProperty and
//! UnicodeMatchPropertyValue, tables 67-69) and Annex B.1.2 (Regular Expressions Patterns, the
//! grammar of web browsers for patterns without the `u` and `v` flags).
//!
//! Written from the specification only. The checker reads the pattern once, left to right:
//! a first linear scan counts the capturing groups and notes whether any group is named
//! (CountLeftCapturingParensWithin, and the GroupName test of B.1.2.9 ParsePattern); the second
//! pass is the grammar itself. Groups and nested `v`-mode classes are kept on explicit stacks
//! (no recursion), so deep nesting cannot overflow the machine stack; nesting is limited to
//! `MAX_DEPTH` levels so that the duplicate-name check stays bounded.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

use crate::unicode::{is_id_continue, is_identifier_part, is_identifier_start};

/// Deepest nesting of groups and character classes accepted (an engine limit, not the spec's).
const MAX_DEPTH: usize = 1000;

/// Checks a RegularExpressionLiteral's body (the source text between the slashes, escapes not
/// yet interpreted) and flags. `annex_b`: use the Annex B.1.2 grammar for patterns without `u`/`v`
/// (a web browser host: true). Returns a short English message on error.
pub fn validate_regexp_literal(body: &str, flags: &str, annex_b: bool) -> Result<(), String> {
    let units: Vec<u16> = body.encode_utf16().collect();
    validate_pattern(&units, flags, annex_b)
}

/// 22.2.3.4 ParsePattern: with [+UnicodeMode] the pattern is a sequence of code points (a
/// lone surrogate stands as itself), else of UTF-16 code units (a character outside the BMP
/// is then two pattern characters).
pub fn pattern_chars(units: &[u16], unicode: bool) -> Vec<u32> {
    if !unicode {
        return units.iter().map(|&u| u as u32).collect();
    }
    let mut out = Vec::with_capacity(units.len());
    let mut i = 0;
    while i < units.len() {
        let c = units[i] as u32;
        if (0xD800..0xDC00).contains(&c) && i + 1 < units.len() && (0xDC00..0xE000).contains(&(units[i + 1] as u32)) {
            out.push(0x10000 + ((c - 0xD800) << 10) + (units[i + 1] as u32 - 0xDC00));
            i += 2;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// The early errors of a pattern given as UTF-16 (a RegExp constructor's string, which may
/// hold lone surrogates) with its flags.
pub fn validate_pattern(units: &[u16], flags: &str, annex_b: bool) -> Result<(), String> {
    let (u, v) = parse_flags(flags)?;
    let unicode = u || v;
    let src = pattern_chars(units, unicode);
    let scan = prescan(&src, v);
    // 22.2.1.1 Pattern: CountLeftCapturingParensWithin(Pattern) must be < 2^32 - 1.
    if scan.captures >= u32::MAX as u64 {
        return Err("too many capturing groups".into());
    }
    let mut p = Parser {
        src: &src,
        pos: 0,
        u: unicode,
        v,
        // ES2025 22.2.3.4 parses every pattern with [+NamedCaptureGroups]; B.1.2.9 parses a
        // non-Unicode pattern with [~NamedCaptureGroups] unless it contains a GroupName.
        n: !annex_b || unicode || scan.has_named,
        b: annex_b && !unicode,
        captures: scan.captures,
        names: HashMap::new(),
        refs: Vec::new(),
        groups: Vec::new(),
    };
    p.pattern()
}

/// 22.2.6.4 / 13.2.7.2: the flags may hold only `d g i m s u v y`, each once, not `u` with `v`.
fn parse_flags(flags: &str) -> Result<(bool, bool), String> {
    let mut seen = 0u8;
    for c in flags.chars() {
        let bit = match c {
            'd' => 0,
            'g' => 1,
            'i' => 2,
            'm' => 3,
            's' => 4,
            'u' => 5,
            'v' => 6,
            'y' => 7,
            _ => return Err(format!("invalid regular expression flag '{c}'")),
        };
        if seen & (1 << bit) != 0 {
            return Err(format!("duplicate regular expression flag '{c}'"));
        }
        seen |= 1 << bit;
    }
    let u = seen & (1 << 5) != 0;
    let v = seen & (1 << 6) != 0;
    if u && v {
        return Err("regular expression flags 'u' and 'v' cannot be used together".into());
    }
    Ok((u, v))
}

struct Scan {
    captures: u64,
    has_named: bool,
}

/// One linear scan: 22.2.1.5 CountLeftCapturingParensWithin, and whether the pattern contains a
/// GroupName (`(?<` not followed by `=` or `!`). Characters escaped with `\` and characters inside
/// classes are skipped (classes nest only with the `v` flag). For a pattern the grammar accepts
/// this is exact; for one it rejects the count does not matter.
fn prescan(s: &[u32], v: bool) -> Scan {
    let mut captures = 0u64;
    let mut has_named = false;
    let mut class_depth = 0usize;
    let mut i = 0;
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    while i < s.len() {
        let c = s[i];
        if c == '\\' as u32 {
            i += 2;
            continue;
        }
        if class_depth > 0 {
            if c == ']' as u32 {
                class_depth -= 1;
            } else if v && c == '[' as u32 {
                class_depth += 1;
            }
        } else if c == '[' as u32 {
            class_depth = 1;
        } else if c == '(' as u32 {
            if at(i + 1) != '?' as u32 {
                captures += 1;
            } else if at(i + 2) == '<' as u32 && at(i + 3) != '=' as u32 && at(i + 3) != '!' as u32 {
                captures += 1;
                has_named = true;
            }
        }
        i += 1;
    }
    Scan { captures, has_named }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GroupKind {
    Top,
    Capture,
    NonCapture,
    Lookahead,
    Lookbehind,
}

/// One open Disjunction (the whole pattern or a group). `cur` holds the group names met in its
/// current Alternative that are not inside a still-open inner group; `all` those of its earlier
/// Alternatives. Names are interned to numbers.
struct Frame {
    kind: GroupKind,
    cur: BTreeSet<u32>,
    all: BTreeSet<u32>,
}

impl Frame {
    fn new(kind: GroupKind) -> Self {
        Frame { kind, cur: BTreeSet::new(), all: BTreeSet::new() }
    }
}

/// The kind of a `v`-mode ClassSetExpression, known after its second operand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SetKind {
    Single,
    Union,
    Intersection,
    Subtraction,
}

/// One open `v`-mode class: what its ClassSetExpression is so far and its MayContainStrings
/// (22.2.1.6) pieces.
struct SetFrame {
    negated: bool,
    kind: SetKind,
    count: usize,
    /// An `&&` or `--` was read and its right operand is still to come.
    pending: bool,
    union: bool,
    inter: bool,
    first: bool,
}

impl SetFrame {
    fn new(negated: bool) -> Self {
        SetFrame { negated, kind: SetKind::Single, count: 0, pending: false, union: false, inter: false, first: false }
    }

    /// Adds an operand (or a ClassSetRange) whose MayContainStrings is `mcs`.
    fn add(&mut self, mcs: bool, is_range: bool) {
        if self.pending {
            self.pending = false;
            if self.kind == SetKind::Intersection {
                self.inter &= mcs;
            }
        } else if self.count == 0 {
            self.first = mcs;
            self.union = mcs;
            self.inter = mcs;
            if is_range {
                self.kind = SetKind::Union;
            }
        } else {
            self.kind = SetKind::Union;
            self.union |= mcs;
        }
        self.count += 1;
    }

    /// 22.2.1.6 MayContainStrings of the ClassContents.
    fn may_contain_strings(&self) -> bool {
        if self.count == 0 {
            return false;
        }
        match self.kind {
            SetKind::Single | SetKind::Union => self.union,
            SetKind::Intersection => self.inter,
            SetKind::Subtraction => self.first,
        }
    }
}

/// A `v`-mode ClassSetOperand as read.
enum Operand {
    /// A ClassSetCharacter with its CharacterValue (it may start a ClassSetRange).
    Char(u32),
    /// A CharacterClassEscape or ClassStringDisjunction, with its MayContainStrings.
    Set(bool),
    /// `[` or `[^` of a NestedClass was read (true: negated).
    Open(bool),
}

struct Parser<'a> {
    src: &'a [u32],
    pos: usize,
    /// [UnicodeMode] (`u` or `v`).
    u: bool,
    /// [UnicodeSetsMode] (`v`).
    v: bool,
    /// [NamedCaptureGroups].
    n: bool,
    /// The Annex B.1.2 grammar is in force (Annex B host, not Unicode mode).
    b: bool,
    captures: u64,
    names: HashMap<String, u32>,
    refs: Vec<String>,
    groups: Vec<Frame>,
}

fn is_digit(c: u32) -> bool {
    (b'0' as u32..=b'9' as u32).contains(&c)
}

fn is_octal(c: u32) -> bool {
    (b'0' as u32..=b'7' as u32).contains(&c)
}

fn hex_value(c: u32) -> Option<u32> {
    char::from_u32(c).and_then(|c| c.to_digit(16))
}

fn is_ascii_letter(c: u32) -> bool {
    c < 0x80 && (c as u8).is_ascii_alphabetic()
}

fn is_lead(c: u32) -> bool {
    (0xD800..=0xDBFF).contains(&c)
}

fn is_trail(c: u32) -> bool {
    (0xDC00..=0xDFFF).contains(&c)
}

/// ASCII view of a pattern character for matching (anything else maps to U+FFFD, which no rule
/// names).
fn ascii(c: u32) -> char {
    if c < 0x80 {
        c as u8 as char
    } else {
        '\u{FFFD}'
    }
}

/// 22.2.1 SyntaxCharacter :: one of ^ $ \ . * + ? ( ) [ ] { } |
fn is_syntax_char(c: u32) -> bool {
    matches!(ascii(c), '^' | '$' | '\\' | '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|')
}

/// 22.2.1 ClassSetSyntaxCharacter :: one of ( ) [ ] { } / - \ |
fn is_class_set_syntax_char(c: u32) -> bool {
    matches!(ascii(c), '(' | ')' | '[' | ']' | '{' | '}' | '/' | '-' | '\\' | '|')
}

/// 22.2.1 ClassSetReservedDoublePunctuator :: one of && !! ## $$ %% ** ++ ,, .. :: ;; << == >>
/// ?? @@ ^^ `` ~~ (the character that is doubled).
fn is_double_punct_char(c: u32) -> bool {
    matches!(
        ascii(c),
        '&' | '!' | '#' | '$' | '%' | '*' | '+' | ',' | '.' | ':' | ';' | '<' | '=' | '>' | '?' | '@' | '^' | '`' | '~'
    )
}

/// 22.2.1 ClassSetReservedPunctuator :: one of & - ! # % , : ; < = > @ ` ~
fn is_class_set_reserved_punct(c: u32) -> bool {
    matches!(ascii(c), '&' | '-' | '!' | '#' | '%' | ',' | ':' | ';' | '<' | '=' | '>' | '@' | '`' | '~')
}

/// Compares two DecimalDigits sequences by their MV, at any length (no overflow).
fn cmp_decimal(a: &[u32], b: &[u32]) -> Ordering {
    let strip = |s: &[u32]| -> usize { s.iter().take_while(|&&c| c == '0' as u32).count() };
    let a = &a[strip(a)..];
    let b = &b[strip(b)..];
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// Puts `src` into `dst`, moving the smaller set into the larger (`BTreeSet::append` rebuilds
/// the whole tree, which would make many alternatives quadratic).
fn merge(dst: &mut BTreeSet<u32>, mut src: BTreeSet<u32>) {
    if src.len() > dst.len() {
        std::mem::swap(dst, &mut src);
    }
    dst.extend(src);
}

fn err<T>(msg: &str) -> Result<T, String> {
    Err(msg.to_string())
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u32> {
        self.src.get(self.pos).copied()
    }

    fn at(&self, off: usize) -> Option<u32> {
        self.src.get(self.pos + off).copied()
    }

    fn at_is(&self, off: usize, c: char) -> bool {
        self.at(off) == Some(c as u32)
    }

    fn peek_is(&self, c: char) -> bool {
        self.at_is(0, c)
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek_is(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    // 22.2.1 Pattern[UnicodeMode, UnicodeSetsMode, NamedCaptureGroups] ::
    //     Disjunction[?UnicodeMode, ?UnicodeSetsMode, ?NamedCaptureGroups]
    // 22.2.1 Disjunction :: Alternative | Alternative `|` Disjunction
    // 22.2.1 Alternative :: [empty] | Alternative Term
    // 22.2.1 Term :: Assertion | Atom | Atom Quantifier
    // B.1.2  Term[~UnicodeMode] :: QuantifiableAssertion Quantifier | Assertion
    //        | ExtendedAtom Quantifier | ExtendedAtom
    // Groups are opened and closed on `self.groups` instead of by recursion.
    fn pattern(&mut self) -> Result<(), String> {
        self.groups.push(Frame::new(GroupKind::Top));
        while let Some(c) = self.peek() {
            match ascii(c) {
                '|' => {
                    self.pos += 1;
                    let f = self.groups.last_mut().expect("frame");
                    let cur = std::mem::take(&mut f.cur);
                    merge(&mut f.all, cur);
                }
                ')' => {
                    if self.groups.len() == 1 {
                        return err("unmatched ')'");
                    }
                    self.pos += 1;
                    let kind = self.close_group();
                    // Lookbehinds are never quantified; lookaheads only in B.1.2
                    // QuantifiableAssertion.
                    let quantifiable = match kind {
                        GroupKind::Lookbehind => false,
                        GroupKind::Lookahead => self.b,
                        _ => true,
                    };
                    if quantifiable {
                        self.quantifier()?;
                    }
                }
                '(' => self.open_group()?,
                _ => {
                    if self.term_atom()? {
                        self.quantifier()?;
                    }
                }
            }
        }
        if self.groups.len() > 1 {
            return err("missing ')'");
        }
        // 22.2.1.1 AtomEscape :: k GroupName: GroupSpecifiersThatMatch(GroupName) must not be
        // empty (checked once every group has been seen).
        for r in &self.refs {
            if !self.names.contains_key(r) {
                return Err(format!("no capturing group named '{r}'"));
            }
        }
        Ok(())
    }

    /// Ends the innermost group: its names (all its Alternatives) join the current Alternative of
    /// the enclosing Disjunction.
    fn close_group(&mut self) -> GroupKind {
        let mut f = self.groups.pop().expect("frame");
        let cur = std::mem::take(&mut f.cur);
        merge(&mut f.all, cur);
        let parent = self.groups.last_mut().expect("top frame");
        merge(&mut parent.cur, f.all);
        f.kind
    }

    // 22.2.1 Atom :: ( GroupSpecifier_opt Disjunction ) | (? RegularExpressionModifiers : Disjunction )
    //     | (? RegularExpressionModifiers - RegularExpressionModifiers : Disjunction )
    // 22.2.1 Assertion :: (?= Disjunction ) | (?! Disjunction ) | (?<= Disjunction ) | (?<! Disjunction )
    // 22.2.1 GroupSpecifier :: ? GroupName
    fn open_group(&mut self) -> Result<(), String> {
        if self.groups.len() >= MAX_DEPTH {
            return err("regular expression nesting too deep");
        }
        self.pos += 1; // (
        let kind = if !self.peek_is('?') {
            GroupKind::Capture
        } else {
            match self.at(1).map(ascii) {
                Some('=') | Some('!') => {
                    self.pos += 2;
                    GroupKind::Lookahead
                }
                Some('<') if self.at_is(2, '=') || self.at_is(2, '!') => {
                    self.pos += 3;
                    GroupKind::Lookbehind
                }
                Some('<') => {
                    self.pos += 1;
                    let name = self.group_name()?;
                    self.declare_name(name)?;
                    GroupKind::Capture
                }
                _ => {
                    self.pos += 1;
                    self.modifiers()?;
                    GroupKind::NonCapture
                }
            }
        };
        self.groups.push(Frame::new(kind));
        Ok(())
    }

    // 22.2.1 RegularExpressionModifiers :: [empty] | RegularExpressionModifiers RegularExpressionModifier
    // 22.2.1 RegularExpressionModifier :: one of i m s
    // 22.2.1.1 Early errors: a modifier repeated within one list; both lists empty around `-`;
    // a modifier both added and removed.
    fn modifiers(&mut self) -> Result<(), String> {
        let read = |p: &mut Self| -> Result<u8, String> {
            let mut set = 0u8;
            while let Some(c) = p.peek() {
                let bit = match ascii(c) {
                    'i' => 1,
                    'm' => 2,
                    's' => 4,
                    _ => break,
                };
                if set & bit != 0 {
                    return err("repeated flag in regular expression modifiers");
                }
                set |= bit;
                p.pos += 1;
            }
            Ok(set)
        };
        let add = read(self)?;
        if self.eat('-') {
            let remove = read(self)?;
            if add == 0 && remove == 0 {
                return err("regular expression modifiers group has no flags");
            }
            if add & remove != 0 {
                return err("flag both added and removed in regular expression modifiers");
            }
        }
        if !self.eat(':') {
            return err("invalid group");
        }
        Ok(())
    }

    /// 22.2.1.1 Pattern early error (ES2025 duplicate named groups): two GroupSpecifiers with one
    /// CapturingGroupName are an error when MightBothParticipate is true, i.e. unless some
    /// Disjunction holds them in different Alternatives. An earlier group of the name conflicts
    /// exactly when it is in the current Alternative of an open Disjunction (`cur`).
    fn declare_name(&mut self, name: String) -> Result<(), String> {
        let next = self.names.len() as u32;
        let id = *self.names.entry(name).or_insert(next);
        if id != next && self.groups.iter().any(|f| f.cur.contains(&id)) {
            return err("duplicate capture group name");
        }
        self.groups.last_mut().expect("frame").cur.insert(id);
        Ok(())
    }

    // 22.2.1 GroupName[UnicodeMode] :: < RegExpIdentifierName[?UnicodeMode] >
    // 22.2.1 RegExpIdentifierStart :: IdentifierStartChar | \ RegExpUnicodeEscapeSequence[+UnicodeMode]
    //     | [~UnicodeMode] UnicodeLeadSurrogate UnicodeTrailSurrogate
    // 22.2.1 RegExpIdentifierPart :: IdentifierPartChar | \ RegExpUnicodeEscapeSequence[+UnicodeMode]
    //     | [~UnicodeMode] UnicodeLeadSurrogate UnicodeTrailSurrogate
    // 22.2.1.1 Early errors: the code point (escaped or not) must be an IdentifierStartChar /
    // IdentifierPartChar.
    fn group_name(&mut self) -> Result<String, String> {
        const BAD: &str = "invalid capture group name";
        if !self.eat('<') {
            return err(BAD);
        }
        let mut name = String::new();
        loop {
            let Some(c) = self.peek() else { return err(BAD) };
            if c == '>' as u32 {
                self.pos += 1;
                break;
            }
            let cp = if c == '\\' as u32 {
                self.pos += 1;
                if !self.eat('u') {
                    return err(BAD);
                }
                match self.unicode_escape_tail(true)? {
                    Some(v) => v,
                    None => return err(BAD),
                }
            } else if !self.u && is_lead(c) && self.at(1).is_some_and(is_trail) {
                let t = self.at(1).unwrap_or(0);
                self.pos += 2;
                0x10000 + ((c - 0xD800) << 10) + (t - 0xDC00)
            } else {
                self.pos += 1;
                c
            };
            let Some(ch) = char::from_u32(cp) else { return err(BAD) };
            let ok = if name.is_empty() { is_identifier_start(ch) } else { is_identifier_part(ch) };
            if !ok {
                return err(BAD);
            }
            name.push(ch);
        }
        if name.is_empty() {
            return err(BAD);
        }
        Ok(name)
    }

    // 22.2.1 Term :: Assertion | Atom (the parts that are not groups)
    // 22.2.1 Assertion :: ^ | $ | \b | \B
    // 22.2.1 Atom :: PatternCharacter | . | \ AtomEscape | CharacterClass
    // B.1.2  ExtendedAtom :: . | \ AtomEscape | \ [lookahead = c] | CharacterClass
    //     | InvalidBracedQuantifier | ExtendedPatternCharacter
    // B.1.2  ExtendedPatternCharacter :: SourceCharacter but not one of ^ $ \ . * + ? ( ) [ |
    // Returns whether a Quantifier may follow.
    fn term_atom(&mut self) -> Result<bool, String> {
        let c = self.src[self.pos];
        match ascii(c) {
            '^' | '$' => {
                self.pos += 1;
                Ok(false)
            }
            '\\' => self.atom_escape(),
            '.' => {
                self.pos += 1;
                Ok(true)
            }
            '[' => {
                self.pos += 1;
                self.character_class()?;
                Ok(true)
            }
            '*' | '+' | '?' => err("nothing to repeat"),
            '{' => {
                if !self.b {
                    return err("lone quantifier brackets");
                }
                // B.1.2.1: ExtendedAtom :: InvalidBracedQuantifier is always an error.
                if self.braced_quantifier()?.is_some() {
                    return err("nothing to repeat");
                }
                self.pos += 1;
                Ok(true)
            }
            '}' | ']' => {
                if !self.b {
                    return err("lone '}' or ']' in regular expression");
                }
                self.pos += 1;
                Ok(true)
            }
            _ => {
                self.pos += 1;
                Ok(true)
            }
        }
    }

    // 22.2.1 Quantifier :: QuantifierPrefix | QuantifierPrefix ?
    // 22.2.1 QuantifierPrefix :: * | + | ? | { DecimalDigits } | { DecimalDigits , }
    //     | { DecimalDigits , DecimalDigits }
    // In B.1.2 a `{` that does not make a QuantifierPrefix is an ExtendedPatternCharacter, read by
    // the next Term.
    fn quantifier(&mut self) -> Result<(), String> {
        match self.peek().map(ascii) {
            Some('*') | Some('+') | Some('?') => self.pos += 1,
            Some('{') => match self.braced_quantifier()? {
                Some(end) => self.pos = end,
                None if self.b => return Ok(()),
                None => return err("incomplete quantifier"),
            },
            _ => return Ok(()),
        }
        self.eat('?');
        Ok(())
    }

    /// Reads `{ DecimalDigits }`, `{ DecimalDigits , }` or `{ DecimalDigits , DecimalDigits }`
    /// at the current `{` without moving; returns the position after `}`, or None if it is not
    /// one. 22.2.1.1: an error if the first number is greater than the second.
    fn braced_quantifier(&self) -> Result<Option<usize>, String> {
        let s = self.src;
        let digits = |mut i: usize| -> usize {
            while i < s.len() && is_digit(s[i]) {
                i += 1;
            }
            i
        };
        let a0 = self.pos + 1;
        let a1 = digits(a0);
        if a1 == a0 {
            return Ok(None);
        }
        match s.get(a1).map(|&c| ascii(c)) {
            Some('}') => return Ok(Some(a1 + 1)),
            Some(',') => {}
            _ => return Ok(None),
        }
        let b0 = a1 + 1;
        let b1 = digits(b0);
        if s.get(b1) != Some(&('}' as u32)) {
            return Ok(None);
        }
        if b1 > b0 && cmp_decimal(&s[a0..a1], &s[b0..b1]) == Ordering::Greater {
            return err("numbers out of order in {} quantifier");
        }
        Ok(Some(b1 + 1))
    }

    // 22.2.1 Atom :: \ AtomEscape ; Assertion :: \b | \B
    // 22.2.1 AtomEscape :: DecimalEscape | CharacterClassEscape | CharacterEscape
    //     | [+NamedCaptureGroups] k GroupName
    // B.1.2  AtomEscape[~UnicodeMode] :: DecimalEscape but only if its CapturingGroupNumber is
    //     <= CountLeftCapturingParensWithin(Pattern) | ... ; ExtendedAtom :: \ [lookahead = c]
    // Returns whether a Quantifier may follow.
    fn atom_escape(&mut self) -> Result<bool, String> {
        self.pos += 1; // \
        let Some(c) = self.peek() else { return err("\\ at end of pattern") };
        match ascii(c) {
            'b' | 'B' => {
                self.pos += 1;
                Ok(false)
            }
            '1'..='9' => {
                // 22.2.1 DecimalEscape :: NonZeroDigit DecimalDigits_opt [lookahead ∉ DecimalDigit]
                let start = self.pos;
                let mut n: u64 = 0;
                while let Some(d) = self.peek().filter(|&d| is_digit(d)) {
                    n = n.saturating_mul(10).saturating_add((d - '0' as u32) as u64);
                    self.pos += 1;
                }
                // 22.2.1.1: CapturingGroupNumber must not exceed the number of groups.
                if n <= self.captures {
                    return Ok(true);
                }
                if self.b {
                    self.pos = start;
                    self.character_escape()?;
                    return Ok(true);
                }
                err("invalid backreference")
            }
            'd' | 'D' | 's' | 'S' | 'w' | 'W' => {
                self.pos += 1;
                Ok(true)
            }
            'p' | 'P' if self.u => {
                self.property_escape()?;
                Ok(true)
            }
            'k' if self.n => {
                self.pos += 1;
                let name = self.group_name()?;
                self.refs.push(name);
                Ok(true)
            }
            // B.1.2 ExtendedAtom :: \ [lookahead = c]: a backslash, then `c` as the next Term.
            'c' if self.b && !self.at(1).is_some_and(is_ascii_letter) => Ok(true),
            _ => {
                self.character_escape()?;
                Ok(true)
            }
        }
    }

    // 22.2.1 CharacterEscape[UnicodeMode] :: ControlEscape | c AsciiLetter | 0 [lookahead ∉ DecimalDigit]
    //     | HexEscapeSequence | RegExpUnicodeEscapeSequence[?UnicodeMode] | IdentityEscape[?UnicodeMode]
    // B.1.2  CharacterEscape adds [~UnicodeMode] LegacyOctalEscapeSequence, and IdentityEscape
    //     [~UnicodeMode] :: SourceCharacterIdentityEscape[?NamedCaptureGroups].
    // At the character after `\`; returns the CharacterValue.
    fn character_escape(&mut self) -> Result<u32, String> {
        let Some(c) = self.peek() else { return err("\\ at end of pattern") };
        self.pos += 1;
        match ascii(c) {
            // 22.2.1 ControlEscape :: one of f n r t v
            'f' => Ok(0x0C),
            'n' => Ok(0x0A),
            'r' => Ok(0x0D),
            't' => Ok(0x09),
            'v' => Ok(0x0B),
            'c' => match self.peek() {
                Some(l) if is_ascii_letter(l) => {
                    self.pos += 1;
                    Ok(l % 32)
                }
                _ => err("invalid \\c escape"),
            },
            '0'..='9' => {
                if c == '0' as u32 && !self.peek().is_some_and(is_digit) {
                    return Ok(0);
                }
                if !self.b {
                    return err("invalid decimal escape");
                }
                if !is_octal(c) {
                    // B.1.2 IdentityEscape: \8 and \9 are the characters 8 and 9.
                    return Ok(c);
                }
                // B.1.2 LegacyOctalEscapeSequence: ZeroToThree takes up to two more octal digits,
                // FourToSeven one more.
                let mut value = c - '0' as u32;
                let more = if c <= '3' as u32 { 2 } else { 1 };
                for _ in 0..more {
                    match self.peek() {
                        Some(d) if is_octal(d) => {
                            value = value * 8 + (d - '0' as u32);
                            self.pos += 1;
                        }
                        _ => break,
                    }
                }
                Ok(value)
            }
            // 22.2.1 HexEscapeSequence :: x HexDigit HexDigit
            'x' => {
                if let (Some(h), Some(l)) = (self.at(0).and_then(hex_value), self.at(1).and_then(hex_value)) {
                    self.pos += 2;
                    return Ok(h * 16 + l);
                }
                if self.b {
                    return Ok(c);
                }
                err("invalid \\x escape")
            }
            'u' => match self.unicode_escape_tail(self.u)? {
                Some(v) => Ok(v),
                None if self.b => Ok(c),
                None => err("invalid Unicode escape"),
            },
            _ => self.identity_escape(c),
        }
    }

    // 22.2.1 IdentityEscape[UnicodeMode] :: [+UnicodeMode] SyntaxCharacter | [+UnicodeMode] /
    //     | [~UnicodeMode] SourceCharacter but not UnicodeIDContinue
    // B.1.2  SourceCharacterIdentityEscape[NamedCaptureGroups] :: [~NamedCaptureGroups]
    //     SourceCharacter but not c | [+NamedCaptureGroups] SourceCharacter but not one of c or k
    fn identity_escape(&self, c: u32) -> Result<u32, String> {
        let ok = if self.u {
            is_syntax_char(c) || c == '/' as u32
        } else if self.b {
            c != 'c' as u32 && !(self.n && c == 'k' as u32)
        } else {
            !char::from_u32(c).is_some_and(is_id_continue)
        };
        if ok {
            Ok(c)
        } else {
            err("invalid escape")
        }
    }

    // 22.2.1 RegExpUnicodeEscapeSequence[UnicodeMode] ::
    //     [+UnicodeMode] u HexLeadSurrogate \u HexTrailSurrogate | [+UnicodeMode] u HexLeadSurrogate
    //     | [+UnicodeMode] u HexTrailSurrogate | [+UnicodeMode] u HexNonSurrogate
    //     | [~UnicodeMode] u Hex4Digits | [+UnicodeMode] u{ CodePoint }
    // 22.2.1 CodePoint :: HexDigits but only if MV of HexDigits <= 0x10FFFF
    // After `u`; None (nothing read) when it is not one.
    fn unicode_escape_tail(&mut self, unicode: bool) -> Result<Option<u32>, String> {
        let s = self.src;
        let hex4 = |i: usize| -> Option<u32> {
            let mut v = 0;
            for k in 0..4 {
                v = v * 16 + hex_value(*s.get(i + k)?)?;
            }
            Some(v)
        };
        if unicode && self.peek_is('{') {
            let mut i = self.pos + 1;
            let mut v: u32 = 0;
            let start = i;
            while let Some(h) = s.get(i).copied().and_then(hex_value) {
                v = (v * 16 + h).min(0x110000);
                i += 1;
            }
            if i > start && s.get(i) == Some(&('}' as u32)) {
                if v > 0x10FFFF {
                    return err("Unicode escape out of range");
                }
                self.pos = i + 1;
                return Ok(Some(v));
            }
            return Ok(None);
        }
        let Some(v) = hex4(self.pos) else { return Ok(None) };
        self.pos += 4;
        if unicode && is_lead(v) && self.peek_is('\\') && self.at_is(1, 'u') {
            if let Some(t) = hex4(self.pos + 2).filter(|&t| is_trail(t)) {
                self.pos += 6;
                return Ok(Some(0x10000 + ((v - 0xD800) << 10) + (t - 0xDC00)));
            }
        }
        Ok(Some(v))
    }

    // 22.2.1 CharacterClassEscape :: [+UnicodeMode] p{ UnicodePropertyValueExpression }
    //     | [+UnicodeMode] P{ UnicodePropertyValueExpression }
    // 22.2.1 UnicodePropertyValueExpression :: UnicodePropertyName = UnicodePropertyValue
    //     | LoneUnicodePropertyNameOrValue
    // 22.2.1.1: the names must be in tables 67-69 / PropertyValueAliases.txt; a binary property of
    // strings needs [+UnicodeSetsMode] and may not be negated with `\P`.
    // At `p` or `P`; returns MayContainStrings.
    fn property_escape(&mut self) -> Result<bool, String> {
        const BAD: &str = "invalid Unicode property escape";
        let negated = self.peek_is('P');
        self.pos += 1;
        if !self.eat('{') {
            return err(BAD);
        }
        let start = self.pos;
        let mut eq = None;
        loop {
            let Some(c) = self.peek() else { return err(BAD) };
            match ascii(c) {
                '}' => break,
                '=' if eq.is_none() => eq = Some(self.pos),
                ch if ch.is_ascii_alphanumeric() || ch == '_' => {}
                _ => return err(BAD),
            }
            self.pos += 1;
        }
        let end = self.pos;
        self.pos += 1; // }
        let text = |a: usize, b: usize| -> String { self.src[a..b].iter().map(|&c| ascii(c)).collect() };
        let strings = match eq {
            Some(e) => {
                let name = text(start, e);
                let value = text(e + 1, end);
                let ok = match name.as_str() {
                    "General_Category" | "gc" => GENERAL_CATEGORY.contains(&value.as_str()),
                    "Script" | "sc" | "Script_Extensions" | "scx" => SCRIPT.contains(&value.as_str()),
                    _ => false,
                };
                if !ok {
                    return err(BAD);
                }
                false
            }
            None => {
                let lone = text(start, end);
                let lone = lone.as_str();
                if GENERAL_CATEGORY.contains(&lone) || BINARY.contains(&lone) {
                    false
                } else if BINARY_OF_STRINGS.contains(&lone) {
                    true
                } else {
                    return err(BAD);
                }
            }
        };
        if strings {
            if !self.v {
                return err("property of strings needs the v flag");
            }
            if negated {
                return err("negated property of strings");
            }
        }
        Ok(strings)
    }

    // 22.2.1 CharacterClass :: [ [lookahead ≠ ^] ClassContents ] | [^ ClassContents ]
    // 22.2.1 ClassContents[UnicodeMode, UnicodeSetsMode] :: [empty]
    //     | [~UnicodeSetsMode] NonemptyClassRanges | [+UnicodeSetsMode] ClassSetExpression
    // 22.2.1 NonemptyClassRanges :: ClassAtom | ClassAtom NonemptyClassRangesNoDash
    //     | ClassAtom - ClassAtom ClassContents
    // 22.2.1 NonemptyClassRangesNoDash :: ClassAtom | ClassAtomNoDash NonemptyClassRangesNoDash
    //     | ClassAtomNoDash - ClassAtom ClassContents
    // 22.2.1.1: a range may not have a class escape at either end (B.1.2.1: only with
    // [UnicodeMode]) and its ends must be in order.
    // After `[`.
    fn character_class(&mut self) -> Result<(), String> {
        if self.v {
            return self.class_set();
        }
        self.eat('^');
        loop {
            let Some(c) = self.peek() else { return err("unterminated character class") };
            if c == ']' as u32 {
                self.pos += 1;
                return Ok(());
            }
            let a = self.class_atom()?;
            if self.peek_is('-') && self.at(1).is_some_and(|d| d != ']' as u32) {
                self.pos += 1;
                let b = self.class_atom()?;
                match (a, b) {
                    (Some(x), Some(y)) => {
                        if x > y {
                            return err("range out of order in character class");
                        }
                    }
                    _ => {
                        if !self.b {
                            return err("invalid character class range");
                        }
                    }
                }
            }
        }
    }

    // 22.2.1 ClassAtom :: - | ClassAtomNoDash
    // 22.2.1 ClassAtomNoDash :: SourceCharacter but not one of \ or ] or - | \ ClassEscape
    // 22.2.1 ClassEscape :: b | [+UnicodeMode] - | CharacterClassEscape | CharacterEscape
    // B.1.2  ClassAtomNoDash :: ... | \ [lookahead = c] ; ClassEscape :: ... | [~UnicodeMode] c ClassControlLetter
    // B.1.2  ClassControlLetter :: DecimalDigit | _
    // Returns the CharacterValue, or None for a class escape (IsCharacterClass).
    fn class_atom(&mut self) -> Result<Option<u32>, String> {
        let c = self.src[self.pos];
        if c != '\\' as u32 {
            self.pos += 1;
            return Ok(Some(c));
        }
        self.pos += 1;
        let Some(e) = self.peek() else { return err("\\ at end of pattern") };
        match ascii(e) {
            'b' => {
                self.pos += 1;
                Ok(Some(0x08))
            }
            '-' if self.u => {
                self.pos += 1;
                Ok(Some(e))
            }
            'd' | 'D' | 's' | 'S' | 'w' | 'W' => {
                self.pos += 1;
                Ok(None)
            }
            'p' | 'P' if self.u => {
                self.property_escape()?;
                Ok(None)
            }
            'c' if self.b => match self.at(1) {
                Some(l) if is_ascii_letter(l) || is_digit(l) || l == '_' as u32 => {
                    self.pos += 2;
                    Ok(Some(l % 32))
                }
                // \ [lookahead = c]: the backslash itself; `c` is the next ClassAtom.
                _ => Ok(Some('\\' as u32)),
            },
            _ => Ok(Some(self.character_escape()?)),
        }
    }

    // 22.2.1 ClassContents[+UnicodeMode, +UnicodeSetsMode] :: [empty] | ClassSetExpression
    // 22.2.1 ClassSetExpression :: ClassUnion | ClassIntersection | ClassSubtraction
    // 22.2.1 ClassUnion :: ClassSetRange ClassUnion_opt | ClassSetOperand ClassUnion_opt
    // 22.2.1 ClassIntersection :: ClassSetOperand && [lookahead ≠ &] ClassSetOperand
    //     | ClassIntersection && [lookahead ≠ &] ClassSetOperand
    // 22.2.1 ClassSubtraction :: ClassSetOperand -- ClassSetOperand | ClassSubtraction -- ClassSetOperand
    // 22.2.1 ClassSetRange :: ClassSetCharacter - ClassSetCharacter
    // 22.2.1 NestedClass :: [ [lookahead ≠ ^] ClassContents ] | [^ ClassContents ] | \ CharacterClassEscape
    // 22.2.1.1: `[^ ClassContents ]` may not have MayContainStrings; a ClassSetRange's ends must
    // be in order. Nested classes are kept on an explicit stack. After the first `[`.
    fn class_set(&mut self) -> Result<(), String> {
        let mut stack = vec![SetFrame::new(self.eat('^'))];
        loop {
            let Some(c) = self.peek() else { return err("unterminated character class") };
            let f = stack.last_mut().expect("class frame");
            if c == ']' as u32 {
                if f.pending {
                    return err("missing operand in character class");
                }
                self.pos += 1;
                let fr = stack.pop().expect("class frame");
                let mcs = fr.may_contain_strings();
                if fr.negated && mcs {
                    return err("negated character class may contain strings");
                }
                match stack.last_mut() {
                    None => return Ok(()),
                    Some(p) => p.add(mcs && !fr.negated, false),
                }
                continue;
            }
            if !f.pending && f.count > 0 {
                let and = c == '&' as u32 && self.at_is(1, '&');
                let minus = c == '-' as u32 && self.at_is(1, '-');
                let op = match f.kind {
                    SetKind::Single if and => Some(SetKind::Intersection),
                    SetKind::Single if minus => Some(SetKind::Subtraction),
                    SetKind::Intersection if and => Some(SetKind::Intersection),
                    SetKind::Subtraction if minus => Some(SetKind::Subtraction),
                    SetKind::Intersection | SetKind::Subtraction => {
                        return err("invalid set operation in character class")
                    }
                    _ => None,
                };
                if let Some(kind) = op {
                    self.pos += 2;
                    if kind == SetKind::Intersection && self.peek_is('&') {
                        return err("invalid set operation in character class");
                    }
                    f.kind = kind;
                    f.pending = true;
                    continue;
                }
            }
            let range_ok = !f.pending;
            match self.class_set_operand()? {
                Operand::Open(negated) => {
                    if stack.len() + self.groups.len() >= MAX_DEPTH {
                        return err("regular expression nesting too deep");
                    }
                    stack.push(SetFrame::new(negated));
                }
                Operand::Set(mcs) => stack.last_mut().expect("class frame").add(mcs, false),
                Operand::Char(a) => {
                    let mut is_range = false;
                    if range_ok && self.peek_is('-') && !self.at_is(1, '-') {
                        self.pos += 1;
                        match self.class_set_operand()? {
                            Operand::Char(b) => {
                                if a > b {
                                    return err("range out of order in character class");
                                }
                            }
                            _ => return err("invalid character class range"),
                        }
                        is_range = true;
                    }
                    stack.last_mut().expect("class frame").add(false, is_range);
                }
            }
        }
    }

    // 22.2.1 ClassSetOperand :: NestedClass | ClassStringDisjunction | ClassSetCharacter
    // 22.2.1 ClassStringDisjunction :: \q{ ClassStringDisjunctionContents }
    fn class_set_operand(&mut self) -> Result<Operand, String> {
        if self.eat('[') {
            return Ok(Operand::Open(self.eat('^')));
        }
        if self.peek_is('\\') {
            match self.at(1).map(ascii) {
                Some('q') if self.at_is(2, '{') => {
                    self.pos += 3;
                    return Ok(Operand::Set(self.class_string_disjunction()?));
                }
                Some('d' | 'D' | 's' | 'S' | 'w' | 'W') => {
                    self.pos += 2;
                    return Ok(Operand::Set(false));
                }
                Some('p' | 'P') => {
                    self.pos += 1;
                    return Ok(Operand::Set(self.property_escape()?));
                }
                _ => {}
            }
        }
        Ok(Operand::Char(self.class_set_character()?))
    }

    // 22.2.1 ClassStringDisjunctionContents :: ClassString | ClassString `|` ClassStringDisjunctionContents
    // 22.2.1 ClassString :: [empty] | NonEmptyClassString
    // 22.2.1 NonEmptyClassString :: ClassSetCharacter NonEmptyClassString_opt
    // After `\q{`; returns MayContainStrings (some ClassString is not one character long).
    fn class_string_disjunction(&mut self) -> Result<bool, String> {
        let mut mcs = false;
        let mut len = 0usize;
        loop {
            match self.peek().map(ascii) {
                None => return err("unterminated \\q{...}"),
                Some('}') => {
                    self.pos += 1;
                    return Ok(mcs || len != 1);
                }
                Some('|') => {
                    self.pos += 1;
                    mcs |= len != 1;
                    len = 0;
                }
                _ => {
                    self.class_set_character()?;
                    len += 1;
                }
            }
        }
    }

    // 22.2.1 ClassSetCharacter :: [lookahead ∉ ClassSetReservedDoublePunctuator] SourceCharacter
    //     but not ClassSetSyntaxCharacter | \ CharacterEscape[+UnicodeMode]
    //     | \ ClassSetReservedPunctuator | \b
    fn class_set_character(&mut self) -> Result<u32, String> {
        let Some(c) = self.peek() else { return err("unterminated character class") };
        if c == '\\' as u32 {
            self.pos += 1;
            let Some(e) = self.peek() else { return err("\\ at end of pattern") };
            if e == 'b' as u32 {
                self.pos += 1;
                return Ok(0x08);
            }
            if is_class_set_reserved_punct(e) {
                self.pos += 1;
                return Ok(e);
            }
            return self.character_escape();
        }
        if is_double_punct_char(c) && self.at(1) == Some(c) {
            return err("invalid set operation in character class");
        }
        if is_class_set_syntax_char(c) {
            return err("invalid character in character class");
        }
        self.pos += 1;
        Ok(c)
    }
}

// ---------------------------------------------------------------------------------------------
// 22.2.2.9 property names and values. Exact names only (no loose matching).

/// Table 67 non-binary property General_Category: every value and alias listed for `gc` in the
/// Unicode Character Database's PropertyValueAliases.txt (Unicode 17.0.0).
/// Every `\p{...}` text the early errors let through (for the property tables' test).
#[cfg(test)]
pub(crate) fn property_names() -> Vec<String> {
    let mut v = Vec::new();
    for g in GENERAL_CATEGORY {
        v.extend([g.to_string(), format!("gc={g}"), format!("General_Category={g}")]);
    }
    for s in SCRIPT {
        v.extend([format!("sc={s}"), format!("Script={s}"), format!("scx={s}"), format!("Script_Extensions={s}")]);
    }
    v.extend(BINARY.iter().chain(BINARY_OF_STRINGS).map(|b| b.to_string()));
    v
}

static GENERAL_CATEGORY: &[&str] = &[
    "C",
    "Other",
    "Cc",
    "Control",
    "cntrl",
    "Cf",
    "Format",
    "Cn",
    "Unassigned",
    "Co",
    "Private_Use",
    "Cs",
    "Surrogate",
    "L",
    "Letter",
    "LC",
    "Cased_Letter",
    "Ll",
    "Lowercase_Letter",
    "Lm",
    "Modifier_Letter",
    "Lo",
    "Other_Letter",
    "Lt",
    "Titlecase_Letter",
    "Lu",
    "Uppercase_Letter",
    "M",
    "Mark",
    "Combining_Mark",
    "Mc",
    "Spacing_Mark",
    "Me",
    "Enclosing_Mark",
    "Mn",
    "Nonspacing_Mark",
    "N",
    "Number",
    "Nd",
    "Decimal_Number",
    "digit",
    "Nl",
    "Letter_Number",
    "No",
    "Other_Number",
    "P",
    "Punctuation",
    "punct",
    "Pc",
    "Connector_Punctuation",
    "Pd",
    "Dash_Punctuation",
    "Pe",
    "Close_Punctuation",
    "Pf",
    "Final_Punctuation",
    "Pi",
    "Initial_Punctuation",
    "Po",
    "Other_Punctuation",
    "Ps",
    "Open_Punctuation",
    "S",
    "Symbol",
    "Sc",
    "Currency_Symbol",
    "Sk",
    "Modifier_Symbol",
    "Sm",
    "Math_Symbol",
    "So",
    "Other_Symbol",
    "Z",
    "Separator",
    "Zl",
    "Line_Separator",
    "Zp",
    "Paragraph_Separator",
    "Zs",
    "Space_Separator",
];

/// Table 67 non-binary properties Script and Script_Extensions: every value and alias listed for
/// `sc` in PropertyValueAliases.txt (Unicode 17.0.0), short name first.
static SCRIPT: &[&str] = &[
    "Adlm",
    "Adlam",
    "Aghb",
    "Caucasian_Albanian",
    "Ahom",
    "Arab",
    "Arabic",
    "Armi",
    "Imperial_Aramaic",
    "Armn",
    "Armenian",
    "Avst",
    "Avestan",
    "Bali",
    "Balinese",
    "Bamu",
    "Bamum",
    "Bass",
    "Bassa_Vah",
    "Batk",
    "Batak",
    "Beng",
    "Bengali",
    "Berf",
    "Beria_Erfe",
    "Bhks",
    "Bhaiksuki",
    "Bopo",
    "Bopomofo",
    "Brah",
    "Brahmi",
    "Brai",
    "Braille",
    "Bugi",
    "Buginese",
    "Buhd",
    "Buhid",
    "Cakm",
    "Chakma",
    "Cans",
    "Canadian_Aboriginal",
    "Cari",
    "Carian",
    "Cham",
    "Cher",
    "Cherokee",
    "Chrs",
    "Chorasmian",
    "Copt",
    "Coptic",
    "Qaac",
    "Cpmn",
    "Cypro_Minoan",
    "Cprt",
    "Cypriot",
    "Cyrl",
    "Cyrillic",
    "Deva",
    "Devanagari",
    "Diak",
    "Dives_Akuru",
    "Dogr",
    "Dogra",
    "Dsrt",
    "Deseret",
    "Dupl",
    "Duployan",
    "Egyp",
    "Egyptian_Hieroglyphs",
    "Elba",
    "Elbasan",
    "Elym",
    "Elymaic",
    "Ethi",
    "Ethiopic",
    "Gara",
    "Garay",
    "Geor",
    "Georgian",
    "Glag",
    "Glagolitic",
    "Gong",
    "Gunjala_Gondi",
    "Gonm",
    "Masaram_Gondi",
    "Goth",
    "Gothic",
    "Gran",
    "Grantha",
    "Grek",
    "Greek",
    "Gujr",
    "Gujarati",
    "Gukh",
    "Gurung_Khema",
    "Guru",
    "Gurmukhi",
    "Hang",
    "Hangul",
    "Hani",
    "Han",
    "Hano",
    "Hanunoo",
    "Hatr",
    "Hatran",
    "Hebr",
    "Hebrew",
    "Hira",
    "Hiragana",
    "Hluw",
    "Anatolian_Hieroglyphs",
    "Hmng",
    "Pahawh_Hmong",
    "Hmnp",
    "Nyiakeng_Puachue_Hmong",
    "Hrkt",
    "Katakana_Or_Hiragana",
    "Hung",
    "Old_Hungarian",
    "Ital",
    "Old_Italic",
    "Java",
    "Javanese",
    "Kali",
    "Kayah_Li",
    "Kana",
    "Katakana",
    "Kawi",
    "Khar",
    "Kharoshthi",
    "Khmr",
    "Khmer",
    "Khoj",
    "Khojki",
    "Kits",
    "Khitan_Small_Script",
    "Knda",
    "Kannada",
    "Krai",
    "Kirat_Rai",
    "Kthi",
    "Kaithi",
    "Lana",
    "Tai_Tham",
    "Laoo",
    "Lao",
    "Latn",
    "Latin",
    "Lepc",
    "Lepcha",
    "Limb",
    "Limbu",
    "Lina",
    "Linear_A",
    "Linb",
    "Linear_B",
    "Lisu",
    "Lyci",
    "Lycian",
    "Lydi",
    "Lydian",
    "Mahj",
    "Mahajani",
    "Maka",
    "Makasar",
    "Mand",
    "Mandaic",
    "Mani",
    "Manichaean",
    "Marc",
    "Marchen",
    "Medf",
    "Medefaidrin",
    "Mend",
    "Mende_Kikakui",
    "Merc",
    "Meroitic_Cursive",
    "Mero",
    "Meroitic_Hieroglyphs",
    "Mlym",
    "Malayalam",
    "Modi",
    "Mong",
    "Mongolian",
    "Mroo",
    "Mro",
    "Mtei",
    "Meetei_Mayek",
    "Mult",
    "Multani",
    "Mymr",
    "Myanmar",
    "Nagm",
    "Nag_Mundari",
    "Nand",
    "Nandinagari",
    "Narb",
    "Old_North_Arabian",
    "Nbat",
    "Nabataean",
    "Newa",
    "Nkoo",
    "Nko",
    "Nshu",
    "Nushu",
    "Ogam",
    "Ogham",
    "Olck",
    "Ol_Chiki",
    "Onao",
    "Ol_Onal",
    "Orkh",
    "Old_Turkic",
    "Orya",
    "Oriya",
    "Osge",
    "Osage",
    "Osma",
    "Osmanya",
    "Ougr",
    "Old_Uyghur",
    "Palm",
    "Palmyrene",
    "Pauc",
    "Pau_Cin_Hau",
    "Perm",
    "Old_Permic",
    "Phag",
    "Phags_Pa",
    "Phli",
    "Inscriptional_Pahlavi",
    "Phlp",
    "Psalter_Pahlavi",
    "Phnx",
    "Phoenician",
    "Plrd",
    "Miao",
    "Prti",
    "Inscriptional_Parthian",
    "Rjng",
    "Rejang",
    "Rohg",
    "Hanifi_Rohingya",
    "Runr",
    "Runic",
    "Samr",
    "Samaritan",
    "Sarb",
    "Old_South_Arabian",
    "Saur",
    "Saurashtra",
    "Sgnw",
    "SignWriting",
    "Shaw",
    "Shavian",
    "Shrd",
    "Sharada",
    "Sidd",
    "Siddham",
    "Sidt",
    "Sidetic",
    "Sind",
    "Khudawadi",
    "Sinh",
    "Sinhala",
    "Sogd",
    "Sogdian",
    "Sogo",
    "Old_Sogdian",
    "Sora",
    "Sora_Sompeng",
    "Soyo",
    "Soyombo",
    "Sund",
    "Sundanese",
    "Sunu",
    "Sunuwar",
    "Sylo",
    "Syloti_Nagri",
    "Syrc",
    "Syriac",
    "Tagb",
    "Tagbanwa",
    "Takr",
    "Takri",
    "Tale",
    "Tai_Le",
    "Talu",
    "New_Tai_Lue",
    "Taml",
    "Tamil",
    "Tang",
    "Tangut",
    "Tavt",
    "Tai_Viet",
    "Tayo",
    "Tai_Yo",
    "Telu",
    "Telugu",
    "Tfng",
    "Tifinagh",
    "Tglg",
    "Tagalog",
    "Thaa",
    "Thaana",
    "Thai",
    "Tibt",
    "Tibetan",
    "Tirh",
    "Tirhuta",
    "Tnsa",
    "Tangsa",
    "Todr",
    "Todhri",
    "Tols",
    "Tolong_Siki",
    "Toto",
    "Tutg",
    "Tulu_Tigalari",
    "Ugar",
    "Ugaritic",
    "Vaii",
    "Vai",
    "Vith",
    "Vithkuqi",
    "Wara",
    "Warang_Citi",
    "Wcho",
    "Wancho",
    "Xpeo",
    "Old_Persian",
    "Xsux",
    "Cuneiform",
    "Yezi",
    "Yezidi",
    "Yiii",
    "Yi",
    "Zanb",
    "Zanabazar_Square",
    "Zinh",
    "Inherited",
    "Qaai",
    "Zyyy",
    "Common",
    "Zzzz",
    "Unknown",
];

/// Table 68 binary Unicode property aliases and their canonical property names (both forms).
static BINARY: &[&str] = &[
    "ASCII",
    "ASCII_Hex_Digit",
    "AHex",
    "Alphabetic",
    "Alpha",
    "Any",
    "Assigned",
    "Bidi_Control",
    "Bidi_C",
    "Bidi_Mirrored",
    "Bidi_M",
    "Case_Ignorable",
    "CI",
    "Cased",
    "Changes_When_Casefolded",
    "CWCF",
    "Changes_When_Casemapped",
    "CWCM",
    "Changes_When_Lowercased",
    "CWL",
    "Changes_When_NFKC_Casefolded",
    "CWKCF",
    "Changes_When_Titlecased",
    "CWT",
    "Changes_When_Uppercased",
    "CWU",
    "Dash",
    "Default_Ignorable_Code_Point",
    "DI",
    "Deprecated",
    "Dep",
    "Diacritic",
    "Dia",
    "Emoji",
    "Emoji_Component",
    "EComp",
    "Emoji_Modifier",
    "EMod",
    "Emoji_Modifier_Base",
    "EBase",
    "Emoji_Presentation",
    "EPres",
    "Extended_Pictographic",
    "ExtPict",
    "Extender",
    "Ext",
    "Grapheme_Base",
    "Gr_Base",
    "Grapheme_Extend",
    "Gr_Ext",
    "Hex_Digit",
    "Hex",
    "IDS_Binary_Operator",
    "IDSB",
    "IDS_Trinary_Operator",
    "IDST",
    "ID_Continue",
    "IDC",
    "ID_Start",
    "IDS",
    "Ideographic",
    "Ideo",
    "Join_Control",
    "Join_C",
    "Logical_Order_Exception",
    "LOE",
    "Lowercase",
    "Lower",
    "Math",
    "Noncharacter_Code_Point",
    "NChar",
    "Pattern_Syntax",
    "Pat_Syn",
    "Pattern_White_Space",
    "Pat_WS",
    "Quotation_Mark",
    "QMark",
    "Radical",
    "Regional_Indicator",
    "RI",
    "Sentence_Terminal",
    "STerm",
    "Soft_Dotted",
    "SD",
    "Terminal_Punctuation",
    "Term",
    "Unified_Ideograph",
    "UIdeo",
    "Uppercase",
    "Upper",
    "Variation_Selector",
    "VS",
    "White_Space",
    "space",
    "XID_Continue",
    "XIDC",
    "XID_Start",
    "XIDS",
];

/// Table 69 binary Unicode properties of strings (only with the `v` flag, never negated).
static BINARY_OF_STRINGS: &[&str] = &[
    "Basic_Emoji",
    "Emoji_Keycap_Sequence",
    "RGI_Emoji_Modifier_Sequence",
    "RGI_Emoji_Flag_Sequence",
    "RGI_Emoji_Tag_Sequence",
    "RGI_Emoji_ZWJ_Sequence",
    "RGI_Emoji",
];

#[cfg(test)]
mod tests {
    use super::validate_regexp_literal as check;

    fn ok(body: &str, flags: &str) {
        assert_eq!(check(body, flags, true), Ok(()), "/{body}/{flags} (Annex B) should be valid");
    }
    fn ok_strict(body: &str, flags: &str) {
        assert_eq!(check(body, flags, false), Ok(()), "/{body}/{flags} (no Annex B) should be valid");
    }
    fn bad(body: &str, flags: &str) {
        assert!(check(body, flags, true).is_err(), "/{body}/{flags} (Annex B) should be an error");
    }
    fn bad_strict(body: &str, flags: &str) {
        assert!(check(body, flags, false).is_err(), "/{body}/{flags} (no Annex B) should be an error");
    }
    /// Valid with Annex B, an error without it.
    fn web_only(body: &str) {
        ok(body, "");
        bad_strict(body, "");
    }
    /// An error in every mode.
    fn bad_all(body: &str) {
        for f in ["", "u", "v"] {
            bad(body, f);
            bad_strict(body, f);
        }
    }
    fn ok_all(body: &str) {
        for f in ["", "u", "v"] {
            ok(body, f);
            ok_strict(body, f);
        }
    }

    #[test]
    fn flags() {
        ok("a", "dgimsuy");
        ok("a", "dgimsvy");
        ok("a", "");
        bad("a", "uv");
        bad("a", "gg");
        bad("a", "x");
        bad("a", "G");
        bad("a", "\u{200C}");
    }

    #[test]
    fn basics() {
        ok_all("");
        ok_all("abc");
        ok_all("a|b|");
        ok_all("|");
        ok_all("(a)(?:b)(?=c)(?!d)(?<=e)(?<!f)");
        ok_all("^a$\\b\\B.");
        ok_all("a*b+c?d*?e+?f??g{1}h{1,}i{1,2}j{1,2}?");
        ok_all("(?:)");
        ok_all("()");
        bad_all("(");
        bad_all(")");
        bad_all("a)");
        bad_all("(?");
        bad_all("(?)");
        bad_all("(?a)");
        bad_all("*");
        bad_all("a**");
        bad_all("a???");
        bad_all("+a");
        bad_all("^*");
        bad_all("$+");
        bad_all("\\b*");
        bad_all("\\B{1}");
        bad_all("(?<=a)*");
        bad_all("(?<!a)+");
        bad_all("\\");
        bad_all("[");
        bad_all("[a");
        bad_all("a{2,1}");
        bad_all("|*");
    }

    #[test]
    fn huge_quantifiers() {
        ok_all("a{99999999999999999999999999999}");
        ok_all("a{99999999999999999999999998,99999999999999999999999999}");
        ok_all("a{0000000000000000000000000005,5}");
        bad_all("a{99999999999999999999999999,99999999999999999999999998}");
        bad_all("a{100000000000000000000,99999999999999999999}");
        ok_all("a{4294967296,4294967297}");
    }

    #[test]
    fn braces_annex_b() {
        web_only("{");
        web_only("}");
        web_only("]");
        web_only("a{");
        web_only("a{1");
        web_only("a{1,");
        web_only("a{,5}");
        web_only("x{a}");
        web_only("{a}");
        bad("{1}", "");
        bad("{1,}", "");
        bad("{1,2}", "");
        bad("a{1}{2}", "");
        bad("a|{1}", "");
        bad("({1})", "");
        bad("a{2,1}", "");
        for f in ["u", "v"] {
            bad("{", f);
            bad("}", f);
            bad("]", f);
            bad("a{", f);
            bad("a{1", f);
        }
    }

    #[test]
    fn quantifiable_assertions() {
        web_only("(?=a)*");
        web_only("(?!a){2}");
        web_only("(?=a)?");
        bad("(?=a)*", "u");
        bad("(?!a)+", "v");
        bad("(?<=a)?", "");
    }

    #[test]
    fn escapes_unicode_mode() {
        for f in ["u", "v"] {
            ok("\\^\\$\\\\\\.\\*\\+\\?\\(\\)\\[\\]\\{\\}\\|\\/", f);
            ok("\\f\\n\\r\\t\\v\\cA\\cz\\0\\x41\\u0041\\u{41}\\u{10FFFF}\\u{000000041}", f);
            ok("\\uD83D\\uDE00\\uD83D\\uD83D\\uDE00", f);
            ok("\\d\\D\\s\\S\\w\\W", f);
            bad("\\u{110000}", f);
            bad("\\u{}", f);
            bad("\\u{12", f);
            bad("\\u12", f);
            bad("\\x1", f);
            bad("\\c", f);
            bad("\\c1", f);
            bad("\\00", f);
            bad("\\01", f);
            bad("\\1", f);
            bad("\\8", f);
            bad("\\a", f);
            bad("\\-", f);
            bad("\\k", f);
            bad("\\q", f);
            bad("\\_", f);
            bad("\\ ", f);
            ok("(a)\\1", f);
            ok("\\1(a)", f);
            bad("(a)\\2", f);
            bad("(a)\\99999999999999999999999", f);
        }
    }

    #[test]
    fn escapes_non_unicode() {
        ok_strict("\\$\\/\\-\\ \\@", "");
        bad_strict("\\_", "");
        bad_strict("\\a", "");
        bad_strict("\\z", "");
        bad_strict("\\x1", "");
        bad_strict("\\u12", "");
        bad_strict("\\u{41}", "");
        bad_strict("\\c", "");
        bad_strict("\\c1", "");
        bad_strict("\\01", "");
        bad_strict("\\1", "");
        bad_strict("\\8", "");
        bad_strict("\\k", "");
        ok_strict("(a)\\1", "");
        ok_strict("\\0", "");
        ok_strict("\\u0041\\x41", "");
        // Annex B
        web_only("\\a");
        web_only("\\_");
        web_only("\\x1");
        web_only("\\u12");
        web_only("\\u{41}");
        web_only("\\c");
        web_only("\\c1");
        web_only("\\c_");
        web_only("\\01");
        web_only("\\1");
        web_only("\\8\\9");
        web_only("\\377\\400\\777");
        web_only("(a)\\2");
        web_only("\\k");
        web_only("\\k<a>");
        web_only("\\p{Lu}");
        web_only("\\P");
        ok("\\c*", "");
        bad("a\\", "");
    }

    #[test]
    fn character_classes() {
        ok_all("[]");
        ok_all("[^]");
        ok_all("[a-z0-9_]");
        ok_all("[\\]]");
        ok_all("[\\d]");
        ok_all("[\\b]");
        ok_all("[\\0]");
        ok_all("[\\^\\$]");
        bad_all("[z-a]");
        bad_all("[\\x42-\\x41]");
        ok("[-a]", "");
        ok("[a-]", "u");
        ok("[a-b-c]", "");
        ok("[--a]", "u");
        bad("[a--]", "");
        bad("[a--]", "u");
        bad("[b-\\b]", "u");
        ok("[\\b-b]", "u");
        // class escapes in ranges: Annex B allows them without u
        web_only("[\\d-a]");
        web_only("[a-\\d]");
        web_only("[\\s-\\d]");
        ok("[\\d-]", "u");
        ok("[-\\d]", "u");
        bad("[\\d-a]", "u");
        bad("[a-\\w]", "u");
        bad("[\\p{L}-z]", "u");
        // \- only in Unicode-mode classes (identity escape otherwise)
        ok("[\\-]", "u");
        ok_strict("[\\-]", "");
        bad("\\-", "u");
        // Annex B class escapes
        web_only("[\\c1]");
        web_only("[\\c_]");
        web_only("[\\c*]");
        web_only("[\\c]");
        web_only("[\\1]");
        web_only("[\\8]");
        web_only("[\\00]");
        web_only("[\\z]");
        bad("[\\c1]", "u");
        bad("[\\1]", "u");
        bad("[\\k]", "u");
        // UTF-16: a non-BMP character is two code units without u
        bad("[💩-💫]", "");
        ok("[💩-💫]", "u");
        ok("[💩-💫]", "v");
        bad("[\\uD83D\\uDCA9-\\uD83D\\uDCAB]", "");
        ok("[\\uD83D\\uDCA9-\\uD83D\\uDCAB]", "u");
        ok("[\\u{1F4A9}-\\u{1F4AB}]", "u");
        bad("[\\u{1F4AB}-\\u{1F4A9}]", "u");
        // Annex B: legacy octal in ranges keeps its value
        ok("[\\1-\\7]", "");
        bad("[\\7-\\1]", "");
        bad("[\\cb-\\ca]", "");
        ok("[\\ca-\\cb]", "");
        ok("[(){}]", "");
        ok("[(){}]", "u");
    }

    #[test]
    fn named_groups() {
        ok_all("(?<a>x)\\k<a>");
        ok_all("\\k<a>(?<a>x)");
        ok_all("(?<$>x)(?<_>y)(?<a1>z)(?<\\u0061b>w)(?<\\u{62}c>v)");
        ok_all("(?<𝒜>x)(?<\\uD835\\uDC9C2>y)(?<\\u{1D49C}3>z)");
        ok_all("(?<a\u{200C}\u{200D}>x)");
        ok("(?<𝒜>.)", "");
        bad_all("(?<>x)");
        bad_all("(?<1a>x)");
        bad_all("(?<a-b>x)");
        bad_all("(?<a");
        bad_all("(?<a>x)\\k<b>");
        bad_all("(?<a>x)\\k");
        bad_all("(?<a>x)\\k<a");
        bad_all("(?<a>x)\\k<>");
        bad_all("(?<\\uD835>x)");
        bad_all("(?<a\\uDC9C>x)");
        bad_all("(?<\\u{110000}>x)");
        bad_all("(?<a\\x41>x)");
        bad_all("(?<\\u0031>x)");
        bad_all("(?<a>x)(?<a>y)");
        bad_all("(?<a>(?<a>y))");
        bad_all("(?<a>x)(?:(?<a>y)|z)");
        bad_all("(?:(?<a>x)|(?<a>y))(?<a>z)");
        bad_all("(?<a>x)|(?<b>y)(?<b>z)");
        // ES2025: duplicates allowed in different alternatives
        ok_all("(?<a>x)|(?<a>y)");
        ok_all("(?:(?<a>x)|(?<a>y))\\k<a>");
        ok_all("(?<a>x)|(?:zz|(?<a>y))");
        ok_all("((?<a>x)|(?<a>y))|(?<a>z)");
        ok_all("(?:(?:(?<a>x)|(?<a>y))|(?<a>z))");
        ok_all("(?<a>x)|(?<\\u0061>y)");
        bad_all("(?<a>x)(?<\\u0061>y)");
        // Unicode mode or any named group: \k must name a group
        bad("\\k<a>", "u");
        bad("\\k<a>(?<b>x)", "");
        bad("\\k(?<b>x)", "");
        bad("[\\k](?<b>x)", "");
        ok("[\\k]", "");
        ok("\\k<a>", "");
        bad_strict("\\k<a>", "");
    }

    #[test]
    fn modifiers() {
        ok_all("(?i:a)");
        ok_all("(?ims:a)");
        ok_all("(?-ims:a)");
        ok_all("(?i-ms:a)");
        ok_all("(?i-:a)");
        ok_all("(?i:a)+");
        bad_all("(?ii:a)");
        bad_all("(?-ii:a)");
        bad_all("(?i-i:a)");
        bad_all("(?-:a)");
        bad_all("(?i)");
        bad_all("(?i-m)");
        bad_all("(?u:a)");
        bad_all("(?I:a)");
        bad_all("(?i--m:a)");
        bad_all("(?-i-m:a)");
    }

    #[test]
    fn property_escapes() {
        for f in ["u", "v"] {
            ok("\\p{L}\\p{Lu}\\p{Letter}\\p{Uppercase_Letter}\\P{gc=Lu}\\p{General_Category=L}", f);
            ok("\\p{sc=Thai}\\p{Script=Latn}\\p{scx=Grek}\\p{Script_Extensions=Greek}\\P{sc=Zzzz}", f);
            ok("\\p{ASCII}\\p{Any}\\p{Alpha}\\p{White_Space}\\P{space}\\p{ExtPict}\\p{RI}", f);
            ok("\\p{sc=Tai_Yo}\\p{sc=Gara}\\p{scx=Hrkt}\\p{gc=punct}\\p{digit}", f);
            ok("[\\p{L}\\P{Nd}]", f);
            bad("\\p{Thai}", f);
            bad("\\p{Latin}", f);
            bad("\\p{lu}", f);
            bad("\\p{ L}", f);
            bad("\\p{L }", f);
            bad("\\p{}", f);
            bad("\\p", f);
            bad("\\p{L", f);
            bad("\\pL", f);
            bad("\\p{gc}", f);
            bad("\\p{Script}", f);
            bad("\\p{General_Category}", f);
            bad("\\p{sc=Lu}", f);
            bad("\\p{gc=Thai}", f);
            bad("\\p{ASCII=Yes}", f);
            bad("\\p{Block=Thai}", f);
            bad("\\p{InThai}", f);
            bad("\\p{IsThai}", f);
            bad("\\p{^L}", f);
            bad("\\p{gc=L=L}", f);
            bad("\\p{Hyphen}", f);
            bad("\\p{Other_Alphabetic}", f);
            bad("\\p{Composition_Exclusion}", f);
            bad("\\p{Line_Break=AL}", f);
        }
        bad("\\p{RGI_Emoji}", "u");
        bad("[\\p{Basic_Emoji}]", "u");
        ok("\\p{RGI_Emoji}\\p{Basic_Emoji}\\p{Emoji_Keycap_Sequence}", "v");
        ok("[\\p{RGI_Emoji_ZWJ_Sequence}\\p{RGI_Emoji_Flag_Sequence}]", "v");
        bad("\\P{RGI_Emoji}", "v");
        bad("[\\P{RGI_Emoji}]", "v");
        bad("[^\\p{RGI_Emoji}]", "v");
        bad("\\p{sc=RGI_Emoji}", "v");
    }

    #[test]
    fn unicode_sets() {
        let v = "v";
        ok("[a&&b]", v);
        ok("[a&&b&&c]", v);
        ok("[a--b--c]", v);
        ok("[\\w--\\d]", v);
        ok("[[a-z]--[aeiou]]", v);
        ok("[[a-z]&&[^aeiou]]", v);
        ok("[\\p{L}--[a-z]]", v);
        ok("[[[[a]]]]", v);
        ok("[^[^[^a]]]", v);
        ok("[a-z0-9]", v);
        ok("[a\\-b]", v);
        ok("[\\&\\-\\!\\#\\%\\,\\:\\;\\<\\=\\>\\@\\`\\~]", v);
        ok("[\\(\\)\\[\\]\\{\\}\\/\\-\\\\\\|]", v);
        ok("[&!#%,:;<=>@`~]", v);
        ok("[a&b]", v);
        ok("[\\q{abc|d|}]", v);
        ok("[\\q{}]", v);
        ok("[^\\q{a|b}]", v);
        ok("[^\\q{a}--\\q{b}]", v);
        ok("[\\b]", v);
        ok("[\\b-z]", v);
        ok("[^[\\q{ab}]&&a]", v);
        bad("[^\\q{ab}]", v);
        bad("[^\\q{}]", v);
        bad("[^\\q{a|}]", v);
        bad("[^[\\q{ab}]]", v);
        bad("[^[\\q{ab}]--a]", v);
        bad("[^\\q{ab}&&\\q{ab}]", v);
        ok("[^\\q{ab}&&a]", v);
        bad("[a&&&b]", v);
        bad("[&&a]", v);
        bad("[a&&]", v);
        bad("[a--]", v);
        bad("[--a]", v);
        bad("[ab&&c]", v);
        bad("[a&&b--c]", v);
        bad("[a--b&&c]", v);
        bad("[a-z&&b]", v);
        bad("[a&&b-z]", v);
        bad("[a-z--b]", v);
        bad("[a--b-z]", v);
        bad("[\\d-a]", v);
        bad("[a-\\d]", v);
        bad("[\\q{a}-b]", v);
        bad("[a-[b]]", v);
        bad("[-]", v);
        bad("[a-]", v);
        bad("[(]", v);
        bad("[)]", v);
        bad("[{]", v);
        bad("[}]", v);
        bad("[/]", v);
        bad("[|]", v);
        bad("[[]", v);
        bad("[a!!b]", v);
        bad("[a##]", v);
        bad("[^^^]", v);
        bad("[a..b]", v);
        bad("[\\q{a]", v);
        bad("[\\q{(}]", v);
        bad("[\\q{\\d}]", v);
        bad("[\\q{[a]}]", v);
        bad("[\\q]", v);
        bad("[\\k]", v);
        bad("[\\1]", v);
        bad("[\\c1]", v);
        bad("[z-a]", v);
        bad("[\\u{1F4AB}-\\u{1F4A9}]", v);
        bad("[a", v);
        bad("[[a]", v);
        bad("[a]]", v);
        ok("[a]]", "");
        ok("[(]", "u");
        ok("[a-]", "u");
    }

    #[test]
    fn deep_nesting() {
        let n = 900;
        let deep = format!("{}a{}", "(".repeat(n), ")".repeat(n));
        ok_all(&deep);
        let deep = format!("{}a{}", "(?:".repeat(n), ")*".repeat(n));
        ok_all(&deep);
        let too_deep = format!("{}a{}", "(".repeat(100_000), ")".repeat(100_000));
        bad(&too_deep, "");
        bad(&"(".repeat(100_000), "u");
        let classes = format!("{}a{}", "[".repeat(n), "]".repeat(n));
        ok(&classes, "v");
        ok(&classes, "");
        let classes = format!("{}a{}", "[".repeat(100_000), "]".repeat(100_000));
        bad(&classes, "v");
        let named: String = (0..2000).map(|i| format!("(?<n{i}>x)|")).collect();
        ok_all(&named);
        let same: String = (0..2000).map(|_| "(?<n>x)|").collect();
        ok_all(&same);
    }

    #[test]
    fn long_patterns_are_linear() {
        // About 250 KB of pattern per case; each must stay well under half a second in a debug build.
        let props = "\\p{Script_Extensions=Zanabazar_Square}".repeat(5_000);
        let cases = [
            ("a|".repeat(125_000), ""),
            ("(?:a)".repeat(50_000), "u"),
            (format!("[{}]", "a-z\\q{abc}".repeat(20_000)), "v"),
            (props.clone(), "u"),
            (format!("[{props}]"), "v"),
            ("(?<a>x)|".repeat(25_000), ""),
            ("\\1".repeat(75_000), ""),
            ("{".repeat(250_000), ""),
        ];
        for (body, flags) in &cases {
            let t = std::time::Instant::now();
            ok(body, flags);
            assert!(t.elapsed().as_secs_f64() < 0.5, "/{}.../{flags} took {:?}", &body[..20], t.elapsed());
        }
    }

    #[test]
    fn odd_input() {
        for f in ["", "u", "v"] {
            for annex in [true, false] {
                for s in [
                    "\\",
                    "(",
                    "[",
                    "\\u",
                    "\\u{",
                    "\\x",
                    "\\c",
                    "\\k<",
                    "(?<",
                    "(?<a",
                    "\\p{",
                    "[\\",
                    "[\\q{",
                    "a{",
                    "a{1,",
                    "\0",
                    "\u{FFFF}",
                    "💩",
                    "\\💩",
                    "(?",
                    "(?-",
                    "[^",
                    "[a-",
                    "\\uD800",
                    "\\uDC00",
                    "\\uD800\\u",
                    "\\uDBFF\\uDFFF",
                ] {
                    let _ = check(s, f, annex);
                }
            }
        }
        // lone surrogates written as escapes
        ok("\\uD800", "u");
        ok("\\uDC00\\uD800", "u");
        ok("[\\uD800-\\uDBFF]", "u");
        ok("\\u{D800}", "u");
        ok("\\💩", "");
        bad("\\💩", "u");
        // in non-Unicode mode `\` + lead surrogate is an identity escape of a non-ID_Continue unit
        ok_strict("\\💩", "");
        // invalid UTF-16 cannot reach here (&str), but non-BMP group names work in both modes
        ok("(?<𝒜𝒜>.)\\k<𝒜𝒜>", "");
    }

    #[test]
    fn backreferences_count_all_groups() {
        ok("\\2(a)(b)", "u");
        ok("(a)[(](b)\\2", "u");
        bad("(a)[(]\\2", "u");
        ok("(a)\\((b)\\2", "u");
        bad("(a)\\(\\2", "u");
        ok("(?<x>a)(?:b)(?=c)(?<=d)(?<!e)(?i:f)\\1", "u");
        bad("(?<x>a)(?:b)(?=c)(?<=d)(?<!e)(?i:f)\\2", "u");
        ok("[[a]\\(](a)\\1", "v");
        bad("[[a]\\(]\\1", "v");
        // with u the trailing digits all belong to the DecimalEscape
        bad("(a)\\10", "u");
        ok("(a)\\10", "");
    }
}
