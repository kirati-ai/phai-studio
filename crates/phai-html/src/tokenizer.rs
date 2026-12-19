//! The tokenizer (HTML Standard 13.2.5): text in, tokens out.
//!
//! It takes borrowed text in pieces cut anywhere and keeps only what a token needs: character tokens are slices of
//! the piece given. New lines are normalized as they are read (13.2.3.5). Where the standard looks ahead
//! (`<!DOCTYPE`, named character references) the characters looked at are held, and given back when they were not
//! what was looked for, so a piece may end between any two of them.

use std::collections::HashSet;

use crate::entities_table::ENTITIES;
use crate::names::{Attribute, Name};

/// A start or end tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: Name,
    pub attributes: Vec<Attribute>,
    pub self_closing: bool,
    /// An attribute was written twice; the first one counts.
    pub had_duplicate_attributes: bool,
}

impl Tag {
    pub fn new(name: Name) -> Tag {
        Tag { name, attributes: Vec::new(), self_closing: false, had_duplicate_attributes: false }
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|a| a.name == *name).map(|a| a.value.as_str())
    }
}

/// A doctype; `None` is the standard's "missing".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Doctype {
    pub name: Option<String>,
    pub public_id: Option<String>,
    pub system_id: Option<String>,
    pub force_quirks: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token<'a> {
    Doctype(Doctype),
    StartTag(Tag),
    EndTag(Tag),
    Comment(String),
    ProcessingInstruction {
        target: String,
        data: String,
    },
    /// One or more characters. U+0000 is in it only in the data and CDATA states.
    Text(&'a str),
    Eof,
}

/// A place in the text: the line, and the UTF-16 unit in it (as editors and other browsers count), from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: u32,
    /// Kept only when parse errors are asked for (otherwise 0).
    pub column: u32,
}

/// A parse error; parsing always goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The standard's code (13.2.2), or for the tree builder's, which have none, a few words.
    pub code: &'static str,
    pub at: Position,
}

/// How the text after a start tag is read (the states the tree builder switches to).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextMode {
    Data,
    Rcdata,
    Rawtext,
    ScriptData,
    Plaintext,
    Cdata,
}

/// What the tokenizer does after a token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Continue,
    Switch(TextMode),
    /// Stop after this token: `feed` returns. Not obeyed after `Text`.
    Pause,
}

/// Takes the tokens: the tree builder, or anything that only wants to look at tags (a preload scanner).
pub trait TokenSink {
    fn token(&mut self, token: Token<'_>, at: Position) -> Next;

    /// True when the "adjusted current node" is not HTML: only there is `<![CDATA[` a CDATA section.
    fn cdata_allowed(&self) -> bool {
        false
    }

    /// True to be told of parse errors (looking for them costs time).
    fn wants_errors(&self) -> bool {
        false
    }

    fn error(&mut self, _error: ParseError) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Data,
    Rcdata,
    Rawtext,
    ScriptData,
    Plaintext,
    TagOpen,
    EndTagOpen,
    TagName,
    // The less-than sign, end tag open and end tag name states of RCDATA, RAWTEXT, script data and script data
    // escaped are the same but for the state they return to.
    TextLessThan(TextKind),
    TextEndTagOpen(TextKind),
    TextEndTagName(TextKind),
    ScriptEscapeStart,
    ScriptEscapeStartDash,
    ScriptEscaped,
    ScriptEscapedDash,
    ScriptEscapedDashDash,
    ScriptDoubleEscapeStart,
    ScriptDoubleEscaped,
    ScriptDoubleEscapedDash,
    ScriptDoubleEscapedDashDash,
    ScriptDoubleEscapedLessThan,
    ScriptDoubleEscapeEnd,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDouble,
    AttributeValueSingle,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentLessThan,
    CommentLessThanBang,
    CommentLessThanBangDash,
    CommentLessThanBangDashDash,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    /// The look ahead for PUBLIC or SYSTEM in "after DOCTYPE name".
    DoctypeKeyword,
    AfterDoctypePublicKeyword,
    BeforeDoctypePublicId,
    DoctypePublicIdDouble,
    DoctypePublicIdSingle,
    AfterDoctypePublicId,
    BetweenDoctypeIds,
    AfterDoctypeSystemKeyword,
    BeforeDoctypeSystemId,
    DoctypeSystemIdDouble,
    DoctypeSystemIdSingle,
    AfterDoctypeSystemId,
    BogusDoctype,
    Cdata,
    CdataBracket,
    CdataEnd,
    PiOpen,
    PiTarget,
    AfterPiTarget,
    PiData,
    PiQuestionable,
    CharacterReference,
    NamedReference,
    AmbiguousAmpersand,
    NumericReference,
    HexReferenceStart,
    HexReference,
    DecimalReference,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextKind {
    Rcdata,
    Rawtext,
    Script,
    ScriptEscaped,
}

impl TextKind {
    fn state(self) -> State {
        match self {
            TextKind::Rcdata => State::Rcdata,
            TextKind::Rawtext => State::Rawtext,
            TextKind::Script => State::ScriptData,
            TextKind::ScriptEscaped => State::ScriptEscaped,
        }
    }
}

type Stops = [bool; 256];

const fn stops(bytes: &[u8]) -> Stops {
    let mut set = [false; 256];
    let mut i = 0;
    while i < bytes.len() {
        set[bytes[i] as usize] = true;
        i += 1;
    }
    // A carriage return is always read by itself, to become a line feed.
    set[b'\r' as usize] = true;
    set
}

static IN_DATA: Stops = stops(b"&<\0");
static IN_RAWTEXT: Stops = stops(b"<\0");
static IN_PLAINTEXT: Stops = stops(b"\0");
static IN_ESCAPED: Stops = stops(b"-<\0");
static IN_TAG_NAME: Stops = stops(b"\t\n\x0C />\0ABCDEFGHIJKLMNOPQRSTUVWXYZ");
static IN_ATTRIBUTE_NAME: Stops = stops(b"\t\n\x0C />=\0\"'<ABCDEFGHIJKLMNOPQRSTUVWXYZ");
static IN_DOUBLE: Stops = stops(b"\"&\0");
static IN_SINGLE: Stops = stops(b"'&\0");
static IN_UNQUOTED: Stops = stops(b"\t\n\x0C &>\0\"'<=`");
static IN_COMMENT: Stops = stops(b"<-\0");
static IN_BOGUS_COMMENT: Stops = stops(b">\0");
static IN_CDATA: Stops = stops(b"]");
static IN_PI_DATA: Stops = stops(b"?>");

const REPLACEMENT: &str = "\u{FFFD}";

/// The part of `ENTITIES` whose names begin with the characters read so far.
#[derive(Clone, Copy, Debug)]
struct Match {
    low: usize,
    high: usize,
    /// The longest whole name so far: its length and its row.
    best: Option<(usize, usize)>,
}

/// From this many attributes on, names already seen are looked up in a set instead of one by one.
const MANY_ATTRIBUTES: usize = 16;

/// The tokenizer. `feed` it pieces of text, then `end` it.
#[derive(Debug)]
pub struct Tokenizer {
    state: State,
    return_state: State,
    report: bool,
    line: u32,
    /// Characters read of this line.
    column: u32,
    /// The last character was a carriage return: a line feed right after it is part of it.
    skip_line_feed: bool,
    /// The standard's "temporary buffer".
    temp: String,
    /// Characters looked at, in the three states that look ahead.
    look: String,
    matching: Match,
    /// Looked at and not used: read again before what follows.
    back: String,
    code: u32,
    // The current tag.
    tag_name: String,
    tag_is_end: bool,
    self_closing: bool,
    attributes: Vec<Attribute>,
    seen: HashSet<Name>,
    duplicates: bool,
    attribute_open: bool,
    attribute_name: String,
    /// Set when the attribute's name is complete; `None` then means a duplicate.
    attribute_done: Option<Option<Name>>,
    attribute_value: String,
    last_start_tag: Option<Name>,
    /// The current comment's data, or processing instruction's.
    comment: String,
    pi_target: String,
    doctype: Doctype,
}

fn is_space(c: u8) -> bool {
    matches!(c, b'\t' | b'\n' | 0x0C | b' ')
}

fn is_noncharacter(c: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&c) || c & 0xFFFE == 0xFFFE
}

/// "Control": C0 and C1 controls, those that are ASCII whitespace not counted.
fn is_wrong_control(c: u32) -> bool {
    matches!(c, 0x01..=0x08 | 0x0B | 0x0E..=0x1F | 0x7F..=0x9F)
}

impl Default for Tokenizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Tokenizer {
    pub fn new() -> Tokenizer {
        Tokenizer {
            state: State::Data,
            return_state: State::Data,
            report: false,
            line: 1,
            column: 0,
            skip_line_feed: false,
            temp: String::new(),
            look: String::new(),
            matching: Match { low: 0, high: 0, best: None },
            back: String::new(),
            code: 0,
            tag_name: String::new(),
            tag_is_end: false,
            self_closing: false,
            attributes: Vec::new(),
            seen: HashSet::new(),
            duplicates: false,
            attribute_open: false,
            attribute_name: String::new(),
            attribute_done: None,
            attribute_value: String::new(),
            last_start_tag: None,
            comment: String::new(),
            pi_target: String::new(),
            doctype: Doctype::default(),
        }
    }

    /// Switches how the text that follows is read (also used to begin a fragment inside `<textarea>` and the like).
    pub fn set_mode(&mut self, mode: TextMode) {
        self.state = match mode {
            TextMode::Data => State::Data,
            TextMode::Rcdata => State::Rcdata,
            TextMode::Rawtext => State::Rawtext,
            TextMode::ScriptData => State::ScriptData,
            TextMode::Plaintext => State::Plaintext,
            TextMode::Cdata => State::Cdata,
        };
    }

    /// The last start tag, which an end tag in RCDATA, RAWTEXT and script data must match.
    pub fn set_last_start_tag(&mut self, name: Name) {
        self.last_start_tag = Some(name);
    }

    pub fn position(&self) -> Position {
        Position { line: self.line, column: self.column }
    }

    /// Reads `text` up to its end or to the token whose answer is `Next::Pause`. Returns how many bytes were read,
    /// and true if it paused: call again with the rest. Between calls other text may come first
    /// (`document.write`).
    pub fn feed<S: TokenSink>(&mut self, sink: &mut S, text: &str) -> (usize, bool) {
        self.report = sink.wants_errors();
        let mut at = 0;
        loop {
            self.read_back(sink);
            if at == text.len() {
                return (at, false);
            }
            let (read, paused) = self.run(sink, &text[at..]);
            at += read;
            if paused {
                return (at, true);
            }
        }
    }

    /// Characters given back by a look ahead: at most 32, all letters, digits, `-`, `[` or `;`, so no token among
    /// them ends in a pause or a look ahead that fails.
    fn read_back<S: TokenSink>(&mut self, sink: &mut S) {
        while !self.back.is_empty() {
            let back = std::mem::take(&mut self.back);
            let mut at = 0;
            while at < back.len() {
                let (read, _) = self.run(sink, &back[at..]);
                at += read;
                if !self.back.is_empty() {
                    self.back.push_str(&back[at..]);
                    break;
                }
            }
        }
    }

    /// The end of the text: what is unfinished is finished as the standard says, and `Token::Eof` is sent.
    pub fn end<S: TokenSink>(&mut self, sink: &mut S) {
        self.report = sink.wants_errors();
        loop {
            match self.state {
                State::NamedReference => self.resolve_reference(sink, None),
                State::MarkupDeclarationOpen => self.not_a_declaration(sink),
                State::DoctypeKeyword => self.not_a_keyword(sink),
                _ => break,
            }
            self.read_back(sink);
        }
        self.end_of_file(sink);
        sink.token(Token::Eof, self.position());
    }

    fn end_of_file<S: TokenSink>(&mut self, sink: &mut S) {
        use State::*;
        // States that reconsume elsewhere do so first.
        loop {
            match self.state {
                TextLessThan(kind) => {
                    self.text(sink, "<");
                    self.state = kind.state();
                }
                TextEndTagOpen(kind) => {
                    self.text(sink, "</");
                    self.state = kind.state();
                }
                TextEndTagName(kind) => self.not_an_end_tag(sink, kind),
                ScriptEscapeStart | ScriptEscapeStartDash => self.state = ScriptData,
                ScriptDoubleEscapeStart => self.state = ScriptEscaped,
                ScriptDoubleEscapedLessThan | ScriptDoubleEscapeEnd => self.state = ScriptDoubleEscaped,
                CharacterReference => {
                    self.flush_reference(sink, "&");
                    self.state = self.return_state;
                }
                AmbiguousAmpersand => self.state = self.return_state,
                NumericReference | HexReferenceStart => self.no_digits(sink),
                HexReference | DecimalReference => {
                    self.error(sink, "missing-semicolon-after-character-reference");
                    self.end_numeric(sink);
                }
                _ => break,
            }
        }
        match self.state {
            Data | Rcdata | Rawtext | ScriptData | Plaintext => {}
            TagOpen => {
                self.error(sink, "eof-before-tag-name");
                self.text(sink, "<");
            }
            EndTagOpen => {
                self.error(sink, "eof-before-tag-name");
                self.text(sink, "</");
            }
            AttributeName => {
                self.end_attribute_name(sink);
                self.error(sink, "eof-in-tag");
            }
            TagName | BeforeAttributeName | AfterAttributeName | BeforeAttributeValue | AttributeValueDouble
            | AttributeValueSingle | AttributeValueUnquoted | AfterAttributeValueQuoted | SelfClosingStartTag => {
                self.error(
                    sink,
                    // "Before attribute value" reconsumes as unquoted: the same error.
                    "eof-in-tag",
                );
            }
            ScriptEscaped
            | ScriptEscapedDash
            | ScriptEscapedDashDash
            | ScriptDoubleEscaped
            | ScriptDoubleEscapedDash
            | ScriptDoubleEscapedDashDash => self.error(sink, "eof-in-script-html-comment-like-text"),
            BogusComment => {
                self.emit_comment(sink);
            }
            CommentStart
            | CommentStartDash
            | Comment
            | CommentLessThan
            | CommentLessThanBang
            | CommentLessThanBangDash
            | CommentLessThanBangDashDash
            | CommentEndDash
            | CommentEnd
            | CommentEndBang => {
                self.error(sink, "eof-in-comment");
                self.emit_comment(sink);
            }
            Doctype | BeforeDoctypeName => {
                self.doctype = Default::default();
                self.doctype_error(sink, "eof-in-doctype");
                self.emit_doctype(sink);
            }
            DoctypeName => {
                self.doctype.name = Some(std::mem::take(&mut self.temp));
                self.doctype_error(sink, "eof-in-doctype");
                self.emit_doctype(sink);
            }
            AfterDoctypeName
            | AfterDoctypePublicKeyword
            | BeforeDoctypePublicId
            | DoctypePublicIdDouble
            | DoctypePublicIdSingle
            | AfterDoctypePublicId
            | BetweenDoctypeIds
            | AfterDoctypeSystemKeyword
            | BeforeDoctypeSystemId
            | DoctypeSystemIdDouble
            | DoctypeSystemIdSingle
            | AfterDoctypeSystemId => {
                self.doctype_error(sink, "eof-in-doctype");
                self.emit_doctype(sink);
            }
            BogusDoctype => {
                self.emit_doctype(sink);
            }
            Cdata => self.error(sink, "eof-in-cdata"),
            CdataBracket => {
                self.text(sink, "]");
                self.error(sink, "eof-in-cdata");
            }
            CdataEnd => {
                self.text(sink, "]]");
                self.error(sink, "eof-in-cdata");
            }
            PiOpen | PiTarget | AfterPiTarget | PiData | PiQuestionable => {
                self.error(sink, "eof-in-processing-instruction")
            }
            // Taken care of above.
            TextLessThan(_)
            | TextEndTagOpen(_)
            | TextEndTagName(_)
            | ScriptEscapeStart
            | ScriptEscapeStartDash
            | ScriptDoubleEscapeStart
            | ScriptDoubleEscapedLessThan
            | ScriptDoubleEscapeEnd
            | MarkupDeclarationOpen
            | DoctypeKeyword
            | CharacterReference
            | NamedReference
            | AmbiguousAmpersand
            | NumericReference
            | HexReferenceStart
            | HexReference
            | DecimalReference => {}
        }
        self.state = Data;
    }

    /// An error at the character about to be read.
    fn error<S: TokenSink>(&mut self, sink: &mut S, code: &'static str) {
        if self.report {
            sink.error(ParseError { code, at: Position { line: self.line, column: self.column + 1 } });
        }
    }

    /// `run` was read whole: the place moves on, and with errors asked for its characters are looked at.
    fn passed<S: TokenSink>(&mut self, sink: &mut S, run: &str) {
        if !self.report {
            self.line += run.bytes().filter(|b| *b == b'\n').count() as u32;
            return;
        }
        for c in run.chars() {
            let n = c as u32;
            if is_noncharacter(n) {
                self.error(sink, "noncharacter-in-input-stream");
            } else if is_wrong_control(n) {
                self.error(sink, "control-character-in-input-stream");
            }
            if c == '\n' {
                self.line += 1;
                self.column = 0;
            } else {
                self.column += c.len_utf16() as u32;
            }
        }
    }

    fn text<S: TokenSink>(&mut self, sink: &mut S, text: &str) {
        if !text.is_empty() {
            sink.token(Token::Text(text), self.position());
        }
    }

    fn in_attribute(&self) -> bool {
        matches!(
            self.return_state,
            State::AttributeValueDouble | State::AttributeValueSingle | State::AttributeValueUnquoted
        )
    }

    /// "Flush code points consumed as a character reference".
    fn flush_reference<S: TokenSink>(&mut self, sink: &mut S, text: &str) {
        if self.in_attribute() {
            self.attribute_value.push_str(text);
        } else {
            self.text(sink, text);
        }
    }

    fn begin_tag(&mut self, is_end: bool) {
        self.tag_name.clear();
        self.tag_is_end = is_end;
        self.self_closing = false;
        self.attributes = Vec::new();
        self.seen.clear();
        self.duplicates = false;
        self.attribute_open = false;
    }

    fn begin_attribute(&mut self) {
        self.close_attribute();
        self.attribute_open = true;
        self.attribute_done = None;
        self.attribute_name.clear();
        self.attribute_value.clear();
    }

    /// Leaving the attribute name state: is it there already?
    fn end_attribute_name<S: TokenSink>(&mut self, sink: &mut S) {
        let name = Name::new(&self.attribute_name);
        let there = if self.attributes.len() < MANY_ATTRIBUTES {
            self.attributes.iter().any(|a| a.name == name)
        } else {
            if self.seen.is_empty() {
                self.seen.extend(self.attributes.iter().map(|a| a.name.clone()));
            }
            !self.seen.insert(name.clone())
        };
        if there {
            self.duplicates = true;
            self.error(sink, "duplicate-attribute");
        }
        self.attribute_done = Some((!there).then_some(name));
    }

    fn close_attribute(&mut self) {
        if std::mem::take(&mut self.attribute_open) {
            if let Some(Some(name)) = self.attribute_done.take() {
                self.attributes.push(Attribute::new(name, std::mem::take(&mut self.attribute_value)));
            }
        }
    }

    /// Emits the tag, in the data state. True if the sink pauses.
    fn emit_tag<S: TokenSink>(&mut self, sink: &mut S) -> bool {
        self.close_attribute();
        self.state = State::Data;
        let tag = Tag {
            name: Name::new(&self.tag_name),
            attributes: std::mem::take(&mut self.attributes),
            self_closing: self.self_closing,
            had_duplicate_attributes: self.duplicates,
        };
        let token = if self.tag_is_end {
            // The place of these is the `>`, which is read.
            self.column = self.column.saturating_sub(1);
            if !tag.attributes.is_empty() {
                self.error(sink, "end-tag-with-attributes");
            }
            if tag.self_closing {
                self.error(sink, "end-tag-with-trailing-solidus");
            }
            self.column += 1;
            Token::EndTag(tag)
        } else {
            self.last_start_tag = Some(tag.name.clone());
            Token::StartTag(tag)
        };
        let next = sink.token(token, self.position());
        self.after_token(next)
    }

    fn after_token(&mut self, next: Next) -> bool {
        match next {
            Next::Continue => false,
            Next::Switch(mode) => {
                self.set_mode(mode);
                false
            }
            Next::Pause => true,
        }
    }

    fn emit_comment<S: TokenSink>(&mut self, sink: &mut S) -> bool {
        self.state = State::Data;
        let next = sink.token(Token::Comment(std::mem::take(&mut self.comment)), self.position());
        self.after_token(next)
    }

    fn emit_doctype<S: TokenSink>(&mut self, sink: &mut S) -> bool {
        self.state = State::Data;
        let next = sink.token(Token::Doctype(std::mem::take(&mut self.doctype)), self.position());
        self.after_token(next)
    }

    fn emit_pi<S: TokenSink>(&mut self, sink: &mut S) -> bool {
        self.state = State::Data;
        let token = Token::ProcessingInstruction {
            target: std::mem::take(&mut self.pi_target),
            data: std::mem::take(&mut self.comment),
        };
        let next = sink.token(token, self.position());
        self.after_token(next)
    }

    fn doctype_error<S: TokenSink>(&mut self, sink: &mut S, code: &'static str) {
        self.error(sink, code);
        self.doctype.force_quirks = true;
    }

    fn appropriate_end_tag(&self) -> bool {
        self.last_start_tag.as_ref().is_some_and(|n| n == self.tag_name.as_str())
    }

    fn not_an_end_tag<S: TokenSink>(&mut self, sink: &mut S, kind: TextKind) {
        self.text(sink, "</");
        let temp = std::mem::take(&mut self.temp);
        self.text(sink, &temp);
        self.state = kind.state();
    }

    /// Nothing the markup declaration open state looks for.
    fn not_a_declaration<S: TokenSink>(&mut self, sink: &mut S) {
        self.give_back(0);
        self.error(sink, "incorrectly-opened-comment");
        self.comment.clear();
        self.state = State::BogusComment;
    }

    fn not_a_keyword<S: TokenSink>(&mut self, sink: &mut S) {
        self.give_back(0);
        self.doctype_error(sink, "invalid-character-sequence-after-doctype-name");
        self.state = State::BogusDoctype;
    }

    /// The characters looked at, from `from` on, are to be read again.
    fn give_back(&mut self, from: usize) {
        self.back.push_str(&self.look[from..]);
        self.column = self.column.saturating_sub((self.look.len() - from) as u32);
        self.look.clear();
    }

    fn begin_reference(&mut self) {
        self.look.clear();
        self.matching = Match { low: 0, high: ENTITIES.len(), best: None };
        self.state = State::NamedReference;
    }

    /// One more character of a name: false if no name goes on like this.
    fn extend_reference(&mut self, c: u8) -> bool {
        let at = self.look.len();
        let rows = &ENTITIES[self.matching.low..self.matching.high];
        let byte = |row: &(&str, u32, u32)| row.0.as_bytes().get(at).copied();
        let low = rows.partition_point(|r| byte(r) < Some(c));
        let high = rows.partition_point(|r| byte(r) <= Some(c));
        if low == high {
            return false;
        }
        let low = self.matching.low + low;
        self.matching.high = self.matching.low + high;
        self.matching.low = low;
        self.look.push(c as char);
        if ENTITIES[low].0.len() == self.look.len() {
            self.matching.best = Some((self.look.len(), low));
        }
        true
    }

    /// The end of the named character reference state: no name goes on with `next`.
    fn resolve_reference<S: TokenSink>(&mut self, sink: &mut S, next: Option<u8>) {
        let Some((length, row)) = self.matching.best else {
            self.flush_reference(sink, "&");
            self.give_back(0);
            self.state = State::AmbiguousAmpersand;
            return;
        };
        self.state = self.return_state;
        let closed = self.look.as_bytes()[length - 1] == b';';
        let next = self.look.as_bytes().get(length).copied().or(next);
        if !closed && self.in_attribute() && next.is_some_and(|c| c == b'=' || c.is_ascii_alphanumeric()) {
            self.attribute_value.push('&');
            self.attribute_value.push_str(&self.look[..length]);
            self.give_back(length);
            return;
        }
        self.give_back(length);
        if !closed {
            self.error(sink, "missing-semicolon-after-character-reference");
        }
        let (_, first, second) = ENTITIES[row];
        for c in [first, second] {
            if let Some(c) = char::from_u32(c).filter(|c| *c != '\0') {
                self.flush_reference(sink, c.encode_utf8(&mut [0; 4]));
            }
        }
    }

    /// "Absence of digits": `&#` or `&#x` and no digit.
    fn no_digits<S: TokenSink>(&mut self, sink: &mut S) {
        self.error(sink, "absence-of-digits-in-numeric-character-reference");
        let temp = std::mem::take(&mut self.temp);
        self.flush_reference(sink, &temp);
        self.state = self.return_state;
    }

    /// 13.2.5.84 Numeric character reference end state.
    fn end_numeric<S: TokenSink>(&mut self, sink: &mut S) {
        // The first column is 0x80 and up; 0 where the table has no row.
        const WINDOWS_1252: [u32; 32] = [
            0x20AC, 0, 0x201A, 0x192, 0x201E, 0x2026, 0x2020, 0x2021, 0x2C6, 0x2030, 0x160, 0x2039, 0x152, 0, 0x17D, 0,
            0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x2DC, 0x2122, 0x161, 0x203A, 0x153, 0, 0x17E,
            0x178,
        ];
        let mut code = self.code;
        if code == 0 {
            self.error(sink, "null-character-reference");
            code = 0xFFFD;
        } else if code > 0x10FFFF {
            self.error(sink, "character-reference-outside-unicode-range");
            code = 0xFFFD;
        } else if (0xD800..=0xDFFF).contains(&code) {
            self.error(sink, "surrogate-character-reference");
            code = 0xFFFD;
        } else if is_noncharacter(code) {
            self.error(sink, "noncharacter-character-reference");
        } else if code == 0x0D || is_wrong_control(code) {
            self.error(sink, "control-character-reference");
            if (0x80..=0x9F).contains(&code) && WINDOWS_1252[code as usize - 0x80] != 0 {
                code = WINDOWS_1252[code as usize - 0x80];
            }
        }
        let c = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
        self.flush_reference(sink, c.encode_utf8(&mut [0; 4]));
        self.state = self.return_state;
    }

    /// The state machine over one piece, until its end, a pause, or characters given back.
    fn run<S: TokenSink>(&mut self, sink: &mut S, text: &str) -> (usize, bool) {
        use State::*;
        let bytes = text.as_bytes();
        let mut at = 0;

        // Takes the longest run with none of the state's special characters; `$run` does something with it.
        macro_rules! run {
            ($stops:expr, |$run:ident| $then:expr) => {
                let length = bytes[at..].iter().position(|b| $stops[*b as usize]).unwrap_or(bytes.len() - at);
                if length > 0 {
                    // The stops are ASCII, so the run ends at a character's edge.
                    let $run = &text[at..at + length];
                    self.passed(sink, $run);
                    at += length;
                    $then;
                    continue;
                }
            };
        }

        while at < bytes.len() {
            if std::mem::take(&mut self.skip_line_feed) && bytes[at] == b'\n' {
                at += 1;
                continue;
            }
            let c = if bytes[at] == b'\r' { b'\n' } else { bytes[at] };
            // Consumes the current character (ASCII only).
            macro_rules! take {
                () => {
                    if bytes[at] == b'\r' {
                        self.skip_line_feed = true;
                    }
                    let one = [c];
                    self.passed(sink, std::str::from_utf8(&one).unwrap_or_default());
                    at += 1;
                };
            }
            // Consumes the current character, whatever it is, onto a buffer.
            macro_rules! take_onto {
                ($buffer:ident) => {
                    if c.is_ascii() {
                        take!();
                        self.$buffer.push(c as char);
                    } else {
                        let one = text[at..].chars().next().unwrap_or_default();
                        let one = &text[at..at + one.len_utf8()];
                        self.passed(sink, one);
                        at += one.len();
                        self.$buffer.push_str(one);
                    }
                };
            }
            macro_rules! null_onto {
                ($buffer:ident) => {{
                    self.error(sink, "unexpected-null-character");
                    take!();
                    self.$buffer.push_str(REPLACEMENT);
                }};
            }
            macro_rules! null_text {
                ($state:expr) => {{
                    self.error(sink, "unexpected-null-character");
                    take!();
                    self.state = $state;
                    self.text(sink, REPLACEMENT);
                }};
            }
            // Consumes the current character and emits it.
            macro_rules! take_text {
                () => {{
                    take!();
                    self.text(sink, (c as char).encode_utf8(&mut [0; 4]));
                }};
            }
            // Consumes the current character and goes to a state.
            macro_rules! to {
                ($state:expr) => {{
                    take!();
                    self.state = $state;
                }};
            }
            macro_rules! reference {
                () => {{
                    self.return_state = self.state;
                    to!(CharacterReference);
                }};
            }
            macro_rules! emit {
                ($emit:ident) => {{
                    take!();
                    if self.$emit(sink) {
                        return (at, true);
                    }
                }};
            }

            match self.state {
                Data => {
                    run!(IN_DATA, |run| self.text(sink, run));
                    match c {
                        b'&' => reference!(),
                        b'<' => to!(TagOpen),
                        0 => {
                            self.error(sink, "unexpected-null-character");
                            take_text!();
                        }
                        _ => take_text!(),
                    }
                }
                Rcdata => {
                    run!(IN_DATA, |run| self.text(sink, run));
                    match c {
                        b'&' => reference!(),
                        b'<' => to!(TextLessThan(TextKind::Rcdata)),
                        0 => null_text!(Rcdata),
                        _ => take_text!(),
                    }
                }
                Rawtext | ScriptData => {
                    run!(IN_RAWTEXT, |run| self.text(sink, run));
                    let (kind, same) = match self.state {
                        Rawtext => (TextKind::Rawtext, Rawtext),
                        _ => (TextKind::Script, ScriptData),
                    };
                    match c {
                        b'<' => to!(TextLessThan(kind)),
                        0 => null_text!(same),
                        _ => take_text!(),
                    }
                }
                Plaintext => {
                    run!(IN_PLAINTEXT, |run| self.text(sink, run));
                    match c {
                        0 => null_text!(Plaintext),
                        _ => take_text!(),
                    }
                }
                TagOpen => match c {
                    b'!' => {
                        self.look.clear();
                        to!(MarkupDeclarationOpen);
                    }
                    b'/' => to!(EndTagOpen),
                    b'a'..=b'z' | b'A'..=b'Z' => {
                        self.begin_tag(false);
                        self.state = TagName;
                    }
                    b'?' => {
                        self.temp.clear();
                        to!(PiOpen);
                    }
                    _ => {
                        self.error(sink, "invalid-first-character-of-tag-name");
                        self.text(sink, "<");
                        self.state = Data;
                    }
                },
                EndTagOpen => match c {
                    b'a'..=b'z' | b'A'..=b'Z' => {
                        self.begin_tag(true);
                        self.state = TagName;
                    }
                    b'>' => {
                        self.error(sink, "missing-end-tag-name");
                        to!(Data);
                    }
                    _ => {
                        self.error(sink, "invalid-first-character-of-tag-name");
                        self.comment.clear();
                        self.state = BogusComment;
                    }
                },
                TagName => {
                    run!(IN_TAG_NAME, |run| self.tag_name.push_str(run));
                    match c {
                        b'/' => to!(SelfClosingStartTag),
                        b'>' => emit!(emit_tag),
                        0 => null_onto!(tag_name),
                        b'A'..=b'Z' => {
                            take!();
                            self.tag_name.push(c.to_ascii_lowercase() as char);
                        }
                        _ => to!(BeforeAttributeName),
                    }
                }
                TextLessThan(kind) => match (c, kind) {
                    (b'/', _) => {
                        self.temp.clear();
                        to!(TextEndTagOpen(kind));
                    }
                    (b'!', TextKind::Script) => {
                        to!(ScriptEscapeStart);
                        self.text(sink, "<!");
                    }
                    (b'a'..=b'z' | b'A'..=b'Z', TextKind::ScriptEscaped) => {
                        self.temp.clear();
                        self.text(sink, "<");
                        self.state = ScriptDoubleEscapeStart;
                    }
                    _ => {
                        self.text(sink, "<");
                        self.state = kind.state();
                    }
                },
                TextEndTagOpen(kind) => {
                    if c.is_ascii_alphabetic() {
                        self.begin_tag(true);
                        self.state = TextEndTagName(kind);
                    } else {
                        self.text(sink, "</");
                        self.state = kind.state();
                    }
                }
                TextEndTagName(kind) => match c {
                    b'a'..=b'z' | b'A'..=b'Z' => {
                        take!();
                        self.tag_name.push(c.to_ascii_lowercase() as char);
                        self.temp.push(c as char);
                    }
                    b'/' if self.appropriate_end_tag() => to!(SelfClosingStartTag),
                    b'>' if self.appropriate_end_tag() => emit!(emit_tag),
                    _ if is_space(c) && self.appropriate_end_tag() => to!(BeforeAttributeName),
                    _ => self.not_an_end_tag(sink, kind),
                },
                ScriptEscapeStart => match c {
                    b'-' => {
                        self.state = ScriptEscapeStartDash;
                        take_text!();
                    }
                    _ => self.state = ScriptData,
                },
                ScriptEscapeStartDash => match c {
                    b'-' => {
                        self.state = ScriptEscapedDashDash;
                        take_text!();
                    }
                    _ => self.state = ScriptData,
                },
                ScriptEscaped | ScriptEscapedDash | ScriptEscapedDashDash => {
                    run!(IN_ESCAPED, |run| {
                        // A `>` right after two dashes ends the escape.
                        self.state =
                            if self.state == ScriptEscapedDashDash && run.starts_with('>') { ScriptData } else { ScriptEscaped };
                        if self.state == ScriptData {
                            // What follows is read again as script data: the same characters, the same text.
                        }
                        self.text(sink, run)
                    });
                    match c {
                        b'-' => {
                            self.state = if self.state == ScriptEscaped { ScriptEscapedDash } else { ScriptEscapedDashDash };
                            take_text!();
                        }
                        b'<' => to!(TextLessThan(TextKind::ScriptEscaped)),
                        0 => null_text!(ScriptEscaped),
                        _ => {
                            self.state = ScriptEscaped;
                            take_text!();
                        }
                    }
                }
                ScriptDoubleEscapeStart | ScriptDoubleEscapeEnd => {
                    let (if_script, other) = match self.state {
                        ScriptDoubleEscapeStart => (ScriptDoubleEscaped, ScriptEscaped),
                        _ => (ScriptEscaped, ScriptDoubleEscaped),
                    };
                    match c {
                        b'a'..=b'z' | b'A'..=b'Z' => {
                            // Only "script" matters: longer names need not be kept.
                            if self.temp.len() < 8 {
                                self.temp.push(c.to_ascii_lowercase() as char);
                            }
                            take_text!();
                        }
                        b'/' | b'>' | b'\t' | b'\n' | 0x0C | b' ' => {
                            self.state = if self.temp == "script" { if_script } else { other };
                            take_text!();
                        }
                        _ => self.state = other,
                    }
                }
                ScriptDoubleEscaped | ScriptDoubleEscapedDash | ScriptDoubleEscapedDashDash => {
                    run!(IN_ESCAPED, |run| {
                        self.state = if self.state == ScriptDoubleEscapedDashDash && run.starts_with('>') {
                            ScriptData
                        } else {
                            ScriptDoubleEscaped
                        };
                        self.text(sink, run)
                    });
                    match c {
                        b'-' => {
                            self.state = if self.state == ScriptDoubleEscaped {
                                ScriptDoubleEscapedDash
                            } else {
                                ScriptDoubleEscapedDashDash
                            };
                            take_text!();
                        }
                        b'<' => {
                            self.state = ScriptDoubleEscapedLessThan;
                            take_text!();
                        }
                        0 => null_text!(ScriptDoubleEscaped),
                        _ => {
                            self.state = ScriptDoubleEscaped;
                            take_text!();
                        }
                    }
                }
                ScriptDoubleEscapedLessThan => match c {
                    b'/' => {
                        self.temp.clear();
                        self.state = ScriptDoubleEscapeEnd;
                        take_text!();
                    }
                    _ => self.state = ScriptDoubleEscaped,
                },
                BeforeAttributeName => match c {
                    b'/' | b'>' => self.state = AfterAttributeName,
                    b'=' => {
                        self.error(sink, "unexpected-equals-sign-before-attribute-name");
                        self.begin_attribute();
                        to!(AttributeName);
                        self.attribute_name.push('=');
                    }
                    _ if is_space(c) => {
                        take!();
                    }
                    _ => {
                        self.begin_attribute();
                        self.state = AttributeName;
                    }
                },
                AttributeName => {
                    run!(IN_ATTRIBUTE_NAME, |run| self.attribute_name.push_str(run));
                    match c {
                        b'=' => {
                            self.end_attribute_name(sink);
                            to!(BeforeAttributeValue);
                        }
                        0 => null_onto!(attribute_name),
                        b'A'..=b'Z' => {
                            take!();
                            self.attribute_name.push(c.to_ascii_lowercase() as char);
                        }
                        b'"' | b'\'' | b'<' => {
                            self.error(sink, "unexpected-character-in-attribute-name");
                            take!();
                            self.attribute_name.push(c as char);
                        }
                        _ => {
                            self.end_attribute_name(sink);
                            self.state = AfterAttributeName;
                        }
                    }
                }
                AfterAttributeName => match c {
                    b'/' => to!(SelfClosingStartTag),
                    b'=' => to!(BeforeAttributeValue),
                    b'>' => emit!(emit_tag),
                    _ if is_space(c) => {
                        take!();
                    }
                    _ => {
                        self.begin_attribute();
                        self.state = AttributeName;
                    }
                },
                BeforeAttributeValue => match c {
                    b'"' => to!(AttributeValueDouble),
                    b'\'' => to!(AttributeValueSingle),
                    b'>' => {
                        self.error(sink, "missing-attribute-value");
                        emit!(emit_tag);
                    }
                    _ if is_space(c) => {
                        take!();
                    }
                    _ => self.state = AttributeValueUnquoted,
                },
                AttributeValueDouble | AttributeValueSingle => {
                    let (stops, quote) =
                        if self.state == AttributeValueDouble { (&IN_DOUBLE, b'"') } else { (&IN_SINGLE, b'\'') };
                    run!(stops, |run| self.attribute_value.push_str(run));
                    match c {
                        b'&' => reference!(),
                        0 => null_onto!(attribute_value),
                        _ if c == quote => to!(AfterAttributeValueQuoted),
                        _ => {
                            take!();
                            self.attribute_value.push(c as char);
                        }
                    }
                }
                AttributeValueUnquoted => {
                    run!(IN_UNQUOTED, |run| self.attribute_value.push_str(run));
                    match c {
                        b'&' => reference!(),
                        b'>' => emit!(emit_tag),
                        0 => null_onto!(attribute_value),
                        b'"' | b'\'' | b'<' | b'=' | b'`' => {
                            self.error(sink, "unexpected-character-in-unquoted-attribute-value");
                            take!();
                            self.attribute_value.push(c as char);
                        }
                        _ => to!(BeforeAttributeName),
                    }
                }
                AfterAttributeValueQuoted => match c {
                    b'/' => to!(SelfClosingStartTag),
                    b'>' => emit!(emit_tag),
                    _ if is_space(c) => to!(BeforeAttributeName),
                    _ => {
                        self.error(sink, "missing-whitespace-between-attributes");
                        self.state = BeforeAttributeName;
                    }
                },
                SelfClosingStartTag => match c {
                    b'>' => {
                        self.self_closing = true;
                        emit!(emit_tag);
                    }
                    _ => {
                        self.error(sink, "unexpected-solidus-in-tag");
                        self.state = BeforeAttributeName;
                    }
                },
                BogusComment => {
                    run!(IN_BOGUS_COMMENT, |run| self.comment.push_str(run));
                    match c {
                        b'>' => emit!(emit_comment),
                        0 => null_onto!(comment),
                        _ => {
                            take!();
                            self.comment.push(c as char);
                        }
                    }
                }
                MarkupDeclarationOpen => {
                    let length = self.look.len();
                    let goes_on = |word: &[u8], exact: bool| {
                        let same = |a: u8, b: u8| if exact { a == b } else { a.eq_ignore_ascii_case(&b) };
                        word.len() > length
                            && self.look.bytes().zip(word).all(|(a, b)| same(a, *b))
                            && same(c, word[length])
                    };
                    if goes_on(b"--", true) || goes_on(b"DOCTYPE", false) || goes_on(b"[CDATA[", true) {
                        take!();
                        self.look.push(c as char);
                        match (self.look.len(), self.look.as_bytes()[0]) {
                            (2, b'-') => {
                                self.comment.clear();
                                self.state = CommentStart;
                            }
                            (7, b'[') if sink.cdata_allowed() => self.state = Cdata,
                            (7, b'[') => {
                                // The place of this error is the last character of `[CDATA[`.
                                self.column = self.column.saturating_sub(1);
                                self.error(sink, "cdata-in-html-content");
                                self.column += 1;
                                self.comment.clear();
                                self.comment.push_str("[CDATA[");
                                self.state = BogusComment;
                            }
                            (7, _) => self.state = Doctype,
                            _ => {}
                        }
                    } else {
                        self.not_a_declaration(sink);
                        if !self.back.is_empty() {
                            return (at, false);
                        }
                    }
                }
                CommentStart => match c {
                    b'-' => to!(CommentStartDash),
                    b'>' => {
                        self.error(sink, "abrupt-closing-of-empty-comment");
                        emit!(emit_comment);
                    }
                    _ => self.state = Comment,
                },
                CommentStartDash => match c {
                    b'-' => to!(CommentEnd),
                    b'>' => {
                        self.error(sink, "abrupt-closing-of-empty-comment");
                        emit!(emit_comment);
                    }
                    _ => {
                        self.comment.push('-');
                        self.state = Comment;
                    }
                },
                Comment => {
                    run!(IN_COMMENT, |run| self.comment.push_str(run));
                    match c {
                        b'<' => {
                            to!(CommentLessThan);
                            self.comment.push('<');
                        }
                        b'-' => to!(CommentEndDash),
                        0 => null_onto!(comment),
                        _ => {
                            take!();
                            self.comment.push(c as char);
                        }
                    }
                }
                CommentLessThan => match c {
                    b'!' => {
                        to!(CommentLessThanBang);
                        self.comment.push('!');
                    }
                    b'<' => {
                        take!();
                        self.comment.push('<');
                    }
                    _ => self.state = Comment,
                },
                CommentLessThanBang => match c {
                    b'-' => to!(CommentLessThanBangDash),
                    _ => self.state = Comment,
                },
                CommentLessThanBangDash => match c {
                    b'-' => to!(CommentLessThanBangDashDash),
                    _ => self.state = CommentEndDash,
                },
                CommentLessThanBangDashDash => {
                    if c != b'>' {
                        self.error(sink, "nested-comment");
                    }
                    self.state = CommentEnd;
                }
                CommentEndDash => match c {
                    b'-' => to!(CommentEnd),
                    _ => {
                        self.comment.push('-');
                        self.state = Comment;
                    }
                },
                CommentEnd => match c {
                    b'>' => emit!(emit_comment),
                    b'!' => to!(CommentEndBang),
                    b'-' => {
                        take!();
                        self.comment.push('-');
                    }
                    _ => {
                        self.comment.push_str("--");
                        self.state = Comment;
                    }
                },
                CommentEndBang => match c {
                    b'-' => {
                        self.comment.push_str("--!");
                        to!(CommentEndDash);
                    }
                    b'>' => {
                        self.error(sink, "incorrectly-closed-comment");
                        emit!(emit_comment);
                    }
                    _ => {
                        self.comment.push_str("--!");
                        self.state = Comment;
                    }
                },
                Doctype => match c {
                    b'>' => self.state = BeforeDoctypeName,
                    _ if is_space(c) => to!(BeforeDoctypeName),
                    _ => {
                        self.error(sink, "missing-whitespace-before-doctype-name");
                        self.state = BeforeDoctypeName;
                    }
                },
                BeforeDoctypeName => match c {
                    _ if is_space(c) => {
                        take!();
                    }
                    b'>' => {
                        self.doctype = Default::default();
                        self.doctype_error(sink, "missing-doctype-name");
                        emit!(emit_doctype);
                    }
                    _ => {
                        self.doctype = Default::default();
                        self.temp.clear();
                        self.state = DoctypeName;
                    }
                },
                DoctypeName => match c {
                    b'>' => {
                        self.doctype.name = Some(std::mem::take(&mut self.temp));
                        emit!(emit_doctype);
                    }
                    0 => null_onto!(temp),
                    b'A'..=b'Z' => {
                        take!();
                        self.temp.push(c.to_ascii_lowercase() as char);
                    }
                    _ if is_space(c) => {
                        self.doctype.name = Some(std::mem::take(&mut self.temp));
                        to!(AfterDoctypeName);
                    }
                    _ => {
                        take_onto!(temp);
                    }
                },
                AfterDoctypeName => match c {
                    b'>' => emit!(emit_doctype),
                    _ if is_space(c) => {
                        take!();
                    }
                    _ => {
                        self.look.clear();
                        self.state = DoctypeKeyword;
                    }
                },
                DoctypeKeyword => {
                    let length = self.look.len();
                    let goes_on = |word: &str| {
                        self.look.eq_ignore_ascii_case(&word[..length]) && c.eq_ignore_ascii_case(&word.as_bytes()[length])
                    };
                    if goes_on("PUBLIC") || goes_on("SYSTEM") {
                        take!();
                        self.look.push(c as char);
                        if length == 5 {
                            self.state = if c.eq_ignore_ascii_case(&b'C') {
                                AfterDoctypePublicKeyword
                            } else {
                                AfterDoctypeSystemKeyword
                            };
                        }
                    } else {
                        self.not_a_keyword(sink);
                        if !self.back.is_empty() {
                            return (at, false);
                        }
                    }
                }
                AfterDoctypePublicKeyword | BeforeDoctypePublicId => match c {
                    b'"' | b'\'' => {
                        if self.state == AfterDoctypePublicKeyword {
                            self.error(sink, "missing-whitespace-after-doctype-public-keyword");
                        }
                        self.doctype.public_id = Some(String::new());
                        to!(if c == b'"' { DoctypePublicIdDouble } else { DoctypePublicIdSingle });
                    }
                    b'>' => {
                        self.doctype_error(sink, "missing-doctype-public-identifier");
                        emit!(emit_doctype);
                    }
                    _ if is_space(c) => to!(BeforeDoctypePublicId),
                    _ => {
                        self.doctype_error(sink, "missing-quote-before-doctype-public-identifier");
                        self.state = BogusDoctype;
                    }
                },
                DoctypePublicIdDouble | DoctypePublicIdSingle | DoctypeSystemIdDouble | DoctypeSystemIdSingle => {
                    let public = matches!(self.state, DoctypePublicIdDouble | DoctypePublicIdSingle);
                    let quote = if matches!(self.state, DoctypePublicIdDouble | DoctypeSystemIdDouble) { b'"' } else { b'\'' };
                    let id = if public { &mut self.doctype.public_id } else { &mut self.doctype.system_id };
                    let id = id.get_or_insert_with(String::new);
                    match c {
                        _ if c == quote => to!(if public { AfterDoctypePublicId } else { AfterDoctypeSystemId }),
                        0 => {
                            id.push_str(REPLACEMENT);
                            self.error(sink, "unexpected-null-character");
                            take!();
                        }
                        b'>' => {
                            let code =
                                if public { "abrupt-doctype-public-identifier" } else { "abrupt-doctype-system-identifier" };
                            self.doctype_error(sink, code);
                            emit!(emit_doctype);
                        }
                        b'\n' => {
                            id.push('\n');
                            take!();
                        }
                        _ => {
                            // To the next character that means something here.
                            let end = |b: &u8| *b == quote || matches!(b, b'>' | 0 | b'\n' | b'\r');
                            let length = bytes[at..].iter().position(end).unwrap_or(bytes.len() - at);
                            let run = &text[at..at + length];
                            id.push_str(run);
                            self.passed(sink, run);
                            at += length;
                        }
                    }
                }
                AfterDoctypePublicId | BetweenDoctypeIds => match c {
                    b'>' => emit!(emit_doctype),
                    b'"' | b'\'' => {
                        if self.state == AfterDoctypePublicId {
                            self.error(sink, "missing-whitespace-between-doctype-public-and-system-identifiers");
                        }
                        self.doctype.system_id = Some(String::new());
                        to!(if c == b'"' { DoctypeSystemIdDouble } else { DoctypeSystemIdSingle });
                    }
                    _ if is_space(c) => to!(BetweenDoctypeIds),
                    _ => {
                        self.doctype_error(sink, "missing-quote-before-doctype-system-identifier");
                        self.state = BogusDoctype;
                    }
                },
                AfterDoctypeSystemKeyword | BeforeDoctypeSystemId => match c {
                    b'"' | b'\'' => {
                        if self.state == AfterDoctypeSystemKeyword {
                            self.error(sink, "missing-whitespace-after-doctype-system-keyword");
                        }
                        self.doctype.system_id = Some(String::new());
                        to!(if c == b'"' { DoctypeSystemIdDouble } else { DoctypeSystemIdSingle });
                    }
                    b'>' => {
                        self.doctype_error(sink, "missing-doctype-system-identifier");
                        emit!(emit_doctype);
                    }
                    _ if is_space(c) => to!(BeforeDoctypeSystemId),
                    _ => {
                        self.doctype_error(sink, "missing-quote-before-doctype-system-identifier");
                        self.state = BogusDoctype;
                    }
                },
                AfterDoctypeSystemId => match c {
                    b'>' => emit!(emit_doctype),
                    _ if is_space(c) => {
                        take!();
                    }
                    _ => {
                        self.error(sink, "unexpected-character-after-doctype-system-identifier");
                        self.state = BogusDoctype;
                    }
                },
                BogusDoctype => {
                    run!(IN_BOGUS_COMMENT, |_run| {});
                    match c {
                        b'>' => emit!(emit_doctype),
                        _ => {
                            if c == 0 {
                                self.error(sink, "unexpected-null-character");
                            }
                            take!();
                        }
                    }
                }
                Cdata => {
                    run!(IN_CDATA, |run| self.text(sink, run));
                    match c {
                        b']' => to!(CdataBracket),
                        _ => take_text!(),
                    }
                }
                CdataBracket => match c {
                    b']' => to!(CdataEnd),
                    _ => {
                        self.text(sink, "]");
                        self.state = Cdata;
                    }
                },
                CdataEnd => match c {
                    b']' => take_text!(),
                    b'>' => to!(Data),
                    _ => {
                        self.text(sink, "]]");
                        self.state = Cdata;
                    }
                },
                PiOpen => match c {
                    b'a'..=b'z' | b'A'..=b'Z' | b'_' => self.state = PiTarget,
                    _ => {
                        self.error(sink, "invalid-first-character-of-processing-instruction-target");
                        self.pi_to_comment();
                    }
                },
                PiTarget => match c {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' => {
                        take!();
                        self.temp.push(c as char);
                    }
                    b'?' | b'>' | b'\t' | b'\n' | 0x0C | b' ' => {
                        let target = self.temp.as_str();
                        if target.eq_ignore_ascii_case("xml") || target.eq_ignore_ascii_case("xml-stylesheet") {
                            self.error(sink, "disallowed-processing-instruction-target");
                            self.pi_to_comment();
                        } else {
                            self.pi_target = std::mem::take(&mut self.temp);
                            self.comment.clear();
                            self.state = AfterPiTarget;
                        }
                    }
                    _ => {
                        self.error(sink, "invalid-processing-instruction-target");
                        self.pi_to_comment();
                    }
                },
                AfterPiTarget => match c {
                    _ if is_space(c) => {
                        take!();
                    }
                    _ => self.state = PiData,
                },
                PiData => {
                    run!(IN_PI_DATA, |run| self.comment.push_str(run));
                    match c {
                        b'?' => to!(PiQuestionable),
                        b'>' => emit!(emit_pi),
                        _ => {
                            take!();
                            self.comment.push(c as char);
                        }
                    }
                }
                PiQuestionable => match c {
                    b'>' => emit!(emit_pi),
                    _ => {
                        self.comment.push('?');
                        self.state = PiData;
                    }
                },
                CharacterReference => match c {
                    b'#' => {
                        self.temp.clear();
                        self.temp.push_str("&#");
                        self.code = 0;
                        to!(NumericReference);
                    }
                    _ if c.is_ascii_alphanumeric() => self.begin_reference(),
                    _ => {
                        self.flush_reference(sink, "&");
                        self.state = self.return_state;
                    }
                },
                NamedReference => {
                    if self.extend_reference(c) {
                        take!();
                        // No name goes on after its semicolon.
                        if c == b';' {
                            self.resolve_reference(sink, None);
                        }
                    } else {
                        self.resolve_reference(sink, Some(c));
                        if !self.back.is_empty() {
                            return (at, false);
                        }
                    }
                }
                AmbiguousAmpersand => {
                    let length =
                        bytes[at..].iter().position(|b| !b.is_ascii_alphanumeric()).unwrap_or(bytes.len() - at);
                    if length > 0 {
                        let run = &text[at..at + length];
                        self.passed(sink, run);
                        at += length;
                        self.flush_reference(sink, run);
                    } else {
                        if c == b';' {
                            self.error(sink, "unknown-named-character-reference");
                        }
                        self.state = self.return_state;
                    }
                }
                NumericReference => match c {
                    b'x' | b'X' => {
                        self.temp.push(c as char);
                        to!(HexReferenceStart);
                    }
                    b'0'..=b'9' => self.state = DecimalReference,
                    _ => self.no_digits(sink),
                },
                HexReferenceStart => {
                    if c.is_ascii_hexdigit() {
                        self.state = HexReference;
                    } else {
                        self.no_digits(sink);
                    }
                }
                HexReference | DecimalReference => {
                    let base = if self.state == HexReference { 16 } else { 10 };
                    match (c as char).to_digit(base) {
                        Some(digit) => {
                            take!();
                            // Past the last code point every number is the same error.
                            self.code = (self.code * base + digit).min(0x110000);
                        }
                        None => {
                            if c == b';' {
                                take!();
                            } else {
                                self.error(sink, "missing-semicolon-after-character-reference");
                            }
                            self.end_numeric(sink);
                        }
                    }
                }
            }
        }
        (at, false)
    }

    /// "Convert the temporary buffer to a comment".
    fn pi_to_comment(&mut self) {
        self.comment.clear();
        self.comment.push('?');
        self.comment.push_str(&self.temp);
        self.state = State::BogusComment;
    }
}
