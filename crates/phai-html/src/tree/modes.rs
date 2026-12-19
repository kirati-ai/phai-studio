//! The insertion modes (13.2.6.4) and the rules for foreign content (13.2.6.5).
//!
//! A rule that says "reprocess the token" gives the token back; one that is done with it gives nothing.

use super::kinds::Kinds;
use super::ordered::NONE;
use super::{foreign, quirks, Mode, Step, TreeBuilder, FOREIGN, HTML, HTML_OR_POINT, SPECIAL_STRICT};
use crate::encoding::sniff::{declared, encoding_in_content};
use crate::encoding::Encoding;
use crate::names::{Name, Namespace};
use crate::sink::{Place, QuirksMode, ShadowInit, TreeSink};
use crate::tokenizer::{Doctype, Next, Tag, TextMode, Token};

type Again<'a> = Option<Token<'a>>;

fn is_space(b: u8) -> bool {
    matches!(b, b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

/// How many bytes of white space the text begins with.
fn spaces(text: &str) -> usize {
    text.bytes().position(|b| !is_space(b)).unwrap_or(text.len())
}

/// How many bytes the text begins with before the next white space.
fn not_spaces(text: &str) -> usize {
    text.bytes().position(is_space).unwrap_or(text.len())
}

fn is_hidden(tag: &Tag) -> bool {
    tag.attribute("type").is_some_and(|t| t.eq_ignore_ascii_case("hidden"))
}

const HEADINGS: [Name; 6] = [Name::H1, Name::H2, Name::H3, Name::H4, Name::H5, Name::H6];
const TABLE_BODIES: [Name; 3] = [Name::TBODY, Name::TFOOT, Name::THEAD];

impl<S: TreeSink> TreeBuilder<S> {
    // ---- Text ----

    pub(super) fn text(&mut self, mut text: &str) {
        while !text.is_empty() {
            let used = if self.text_is_foreign() { self.foreign_text(text) } else { self.text_in(self.mode, text) };
            text = &text[used..];
        }
    }

    fn text_is_foreign(&self) -> bool {
        self.adjusted_current().is_some_and(|(namespace, kinds)| {
            namespace != Namespace::Html && !kinds.any(Kinds::MATH_TEXT | Kinds::HTML_POINT)
        })
    }

    fn foreign_text(&mut self, text: &str) -> usize {
        if text.as_bytes()[0] == 0 {
            self.error("unexpected null character in foreign content");
            self.insert_text("\u{FFFD}");
            return 1;
        }
        let length = text.bytes().position(|b| b == 0).unwrap_or(text.len());
        self.insert_text(&text[..length]);
        self.frameset_ok &= spaces(&text[..length]) == length;
        length
    }

    /// Deals with the beginning of `text` by the rules of `mode`, and tells how much that was: 0 when the mode was
    /// changed and the text must be looked at again.
    fn text_in(&mut self, mode: Mode, text: &str) -> usize {
        let space = spaces(text);
        match mode {
            Mode::Initial | Mode::BeforeHtml | Mode::BeforeHead if space > 0 => return space,
            Mode::InHead
            | Mode::InHeadNoscript
            | Mode::AfterHead
            | Mode::InColumnGroup
            | Mode::InFrameset
            | Mode::AfterFrameset
                if space > 0 =>
            {
                self.insert_text(&text[..space]);
                return space;
            }
            Mode::AfterBody | Mode::AfterAfterBody | Mode::AfterAfterFrameset if space > 0 => {
                return self.text_in_body(&text[..space]);
            }
            _ => {}
        }
        match mode {
            Mode::Initial
            | Mode::BeforeHtml
            | Mode::BeforeHead
            | Mode::InHead
            | Mode::InHeadNoscript
            | Mode::AfterHead => self.leave_head_mode(mode),
            Mode::InBody | Mode::InCaption | Mode::InCell | Mode::InTemplate => return self.text_in_body(text),
            Mode::Text => {
                self.insert_text(text);
                return text.len();
            }
            Mode::InTable | Mode::InTableBody | Mode::InRow => {
                if self.current().is_some_and(|e| {
                    e.kinds.any(Kinds::FOSTERS) || (e.namespace == Namespace::Html && e.name == Name::TEMPLATE)
                }) {
                    self.original_mode = self.mode;
                    self.mode = Mode::InTableText;
                } else {
                    self.error("text in a table");
                    return self.fostered(|this| this.text_in_body(text));
                }
            }
            Mode::InTableText => {
                let length = text.bytes().position(|b| b == 0).unwrap_or(text.len());
                if length == 0 {
                    self.error("unexpected null character in a table");
                    return 1;
                }
                self.table_text.push_str(&text[..length]);
                return length;
            }
            Mode::InColumnGroup => {
                if !self.current_is(&Name::COLGROUP) {
                    self.error("text in a column group");
                    return not_spaces(text);
                }
                self.pop();
                self.mode = Mode::InTable;
            }
            Mode::AfterBody | Mode::AfterAfterBody => {
                self.error("text after the body");
                self.mode = Mode::InBody;
            }
            Mode::InFrameset | Mode::AfterFrameset | Mode::AfterAfterFrameset => {
                self.error("text in a frameset");
                return not_spaces(text);
            }
        }
        0
    }

    fn text_in_body(&mut self, text: &str) -> usize {
        let length = text.bytes().position(|b| b == 0).unwrap_or(text.len());
        if length == 0 {
            self.error("unexpected null character");
            return 1;
        }
        self.reconstruct();
        self.insert_text(&text[..length]);
        self.frameset_ok &= spaces(&text[..length]) == length;
        length
    }

    /// The first token after text in a table.
    pub(super) fn end_table_text(&mut self) {
        let text = std::mem::take(&mut self.table_text);
        self.mode = self.original_mode;
        if spaces(&text) == text.len() {
            self.insert_text(&text);
        } else {
            self.error("text in a table");
            self.fostered(|this| this.text_in_body(&text));
        }
        self.flush();
        self.table_text = text;
        self.table_text.clear();
    }

    fn fostered<T>(&mut self, then: impl FnOnce(&mut Self) -> T) -> T {
        self.foster = true;
        let result = then(self);
        self.foster = false;
        result
    }

    /// "Anything else" of the modes before the body: what was not written is made, and the next mode looks at the
    /// same token.
    fn leave_head_mode(&mut self, mode: Mode) {
        self.mode = match mode {
            Mode::Initial => {
                if !self.options.srcdoc {
                    self.error("no doctype");
                    self.set_quirks(QuirksMode::Quirks);
                }
                Mode::BeforeHtml
            }
            Mode::BeforeHtml => {
                self.insert_root(Vec::new(), false);
                Mode::BeforeHead
            }
            Mode::BeforeHead => {
                self.insert_implied(Name::HEAD);
                self.remember_head();
                Mode::InHead
            }
            Mode::InHead => {
                self.pop();
                Mode::AfterHead
            }
            Mode::InHeadNoscript => {
                self.error("content not allowed in a noscript in the head");
                self.pop();
                Mode::InHead
            }
            _ => {
                self.insert_implied(Name::BODY);
                self.frameset_ok = true;
                Mode::InBody
            }
        };
    }

    fn remember_head(&mut self) {
        self.head = self.current().map(|e| e.node.clone());
    }

    // ---- Every other token ----

    /// The tree construction dispatcher.
    pub(super) fn dispatch(&mut self, token: Token<'_>) {
        let mut token = Some(token);
        while let Some(this) = token {
            token = if self.is_foreign(&this) { self.foreign(this) } else { self.by_mode(self.mode, this) };
        }
    }

    fn is_foreign(&self, token: &Token<'_>) -> bool {
        let Some((namespace, kinds)) = self.adjusted_current() else { return false };
        if namespace == Namespace::Html {
            return false;
        }
        match token {
            Token::StartTag(tag) => {
                !(kinds.any(Kinds::HTML_POINT)
                    || kinds.any(Kinds::MATH_TEXT) && tag.name != Name::MGLYPH && tag.name != Name::MALIGNMARK
                    || kinds.any(Kinds::ANNOTATION_XML) && tag.name == Name::SVG)
            }
            Token::Eof => false,
            _ => true,
        }
    }

    fn by_mode<'a>(&mut self, mode: Mode, token: Token<'a>) -> Again<'a> {
        match token {
            Token::StartTag(tag) => self.start_tag(mode, tag).map(Token::StartTag),
            Token::EndTag(tag) => self.end_tag(mode, tag).map(Token::EndTag),
            Token::Eof => self.end_of_file(mode).then_some(Token::Eof),
            Token::Doctype(doctype) => {
                self.doctype(mode, doctype);
                None
            }
            Token::Comment(data) => {
                let place = self.note_place(mode);
                self.sink.insert_comment(&place, data);
                None
            }
            Token::ProcessingInstruction { target, data } => {
                let place = self.note_place(mode);
                self.sink.insert_processing_instruction(&place, target, data);
                None
            }
            Token::Text(_) => None,
        }
    }

    /// Where a comment or a processing instruction goes.
    fn note_place(&mut self, mode: Mode) -> Place<S::Node> {
        match mode {
            Mode::Initial | Mode::BeforeHtml | Mode::AfterAfterBody | Mode::AfterAfterFrameset => {
                Place::Inside(self.sink.document())
            }
            Mode::AfterBody => self.place_in(self.open.first()),
            _ => self.place(),
        }
    }

    fn doctype(&mut self, mode: Mode, doctype: Doctype) {
        if mode != Mode::Initial {
            return self.error("unexpected doctype");
        }
        let known = |id: &Option<String>| id.as_deref().is_none_or(|id| id == "about:legacy-compat");
        if doctype.name.as_deref() != Some("html") || doctype.public_id.is_some() || !known(&doctype.system_id) {
            self.error("unknown doctype");
        }
        let mode = quirks::quirks_mode(&doctype);
        self.sink.append_doctype(
            doctype.name.unwrap_or_default(),
            doctype.public_id.unwrap_or_default(),
            doctype.system_id.unwrap_or_default(),
        );
        if !self.options.srcdoc {
            self.set_quirks(mode);
        }
        self.mode = Mode::BeforeHtml;
    }

    /// True if the end must be looked at again, by a new mode.
    fn end_of_file(&mut self, mode: Mode) -> bool {
        match mode {
            Mode::Initial
            | Mode::BeforeHtml
            | Mode::BeforeHead
            | Mode::InHead
            | Mode::InHeadNoscript
            | Mode::AfterHead => {
                self.leave_head_mode(mode);
                return true;
            }
            Mode::Text => {
                self.error("the page ends inside an element that holds only text");
                if self.current_is(&Name::SCRIPT) {
                    if let Some(node) = self.current().map(|e| e.node.clone()) {
                        self.sink.script_already_started(&node);
                    }
                }
                self.pop();
                self.mode = self.original_mode;
                return true;
            }
            Mode::AfterBody
            | Mode::InFrameset
            | Mode::AfterFrameset
            | Mode::AfterAfterBody
            | Mode::AfterAfterFrameset => {
                if mode == Mode::InFrameset && self.open.len() > 1 {
                    self.error("the page ends inside a frameset");
                }
            }
            _ if !self.template_modes.is_empty() => {
                if self.last(&Name::TEMPLATE) > 0 {
                    self.error("the page ends inside a template");
                    self.pop_until(&Name::TEMPLATE);
                    self.clear_to_marker();
                    self.template_modes.pop();
                    self.reset_mode();
                    return true;
                }
            }
            _ => self.check_all_closed(),
        }
        self.stop();
        false
    }

    fn check_all_closed(&mut self) {
        if self.unclosable > 0 {
            self.error("elements left open at the end of the body");
        }
    }

    // ---- Start tags ----

    fn start_tag(&mut self, mode: Mode, tag: Tag) -> Option<Tag> {
        let name = tag.name.clone();
        let name = name.as_str();
        // `<html>` is the same in nearly every mode.
        if name == "html" && !matches!(mode, Mode::Initial | Mode::BeforeHtml | Mode::Text | Mode::InTemplate) {
            return self.start_in_body(tag);
        }
        match mode {
            Mode::Initial => {
                self.leave_head_mode(mode);
                Some(tag)
            }
            Mode::BeforeHtml => {
                if name == "html" {
                    self.insert_root(tag.attributes, tag.had_duplicate_attributes);
                    self.mode = Mode::BeforeHead;
                    return None;
                }
                self.leave_head_mode(mode);
                Some(tag)
            }
            Mode::BeforeHead => {
                if name == "head" {
                    self.insert_html(tag);
                    self.remember_head();
                    self.mode = Mode::InHead;
                    return None;
                }
                self.leave_head_mode(mode);
                Some(tag)
            }
            Mode::InHead => self.start_in_head(tag),
            Mode::InHeadNoscript => match name {
                "basefont" | "bgsound" | "link" | "meta" | "noframes" | "style" => self.start_in_head(tag),
                "head" | "noscript" => self.ignore("start tag not allowed in a noscript in the head"),
                _ => {
                    self.leave_head_mode(mode);
                    Some(tag)
                }
            },
            Mode::AfterHead => match name {
                "body" => {
                    self.insert_html(tag);
                    self.frameset_ok = false;
                    self.mode = Mode::InBody;
                    None
                }
                "frameset" => {
                    self.insert_html(tag);
                    self.mode = Mode::InFrameset;
                    None
                }
                "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style" | "template"
                | "title" => {
                    self.error("element for the head after it");
                    let head = self.head.clone()?;
                    let kinds = super::kinds(Namespace::Html, &Name::HEAD, &[]);
                    let place = Place::Inside(head.clone());
                    let index = self.open_element(&Name::HEAD, Namespace::Html, kinds, head, &place);
                    let entry = self.elements[index as usize].open;
                    let again = self.start_in_head(tag);
                    self.remove_open(entry);
                    again
                }
                "head" => self.ignore("a second head"),
                _ => {
                    self.leave_head_mode(mode);
                    Some(tag)
                }
            },
            Mode::InBody => self.start_in_body(tag),
            // The tokenizer makes no start tag in text.
            Mode::Text | Mode::InTableText => None,
            Mode::InTable => self.start_in_table(tag),
            Mode::InCaption => match name {
                "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                    self.close_caption().then_some(tag)
                }
                _ => self.start_in_body(tag),
            },
            Mode::InColumnGroup => match name {
                "col" => {
                    self.insert_void(tag);
                    None
                }
                "template" => self.start_in_head(tag),
                _ => self.leave_column_group().then_some(tag),
            },
            Mode::InTableBody => match name {
                "tr" => {
                    self.clear_to(&TABLE_BODIES);
                    self.insert_html(tag);
                    self.mode = Mode::InRow;
                    None
                }
                "td" | "th" => {
                    self.error("a cell outside a row");
                    self.clear_to(&TABLE_BODIES);
                    self.insert_implied(Name::TR);
                    self.mode = Mode::InRow;
                    Some(tag)
                }
                "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => self.close_table_body().then_some(tag),
                _ => self.start_in_table(tag),
            },
            Mode::InRow => match name {
                "td" | "th" => {
                    self.clear_to(&[Name::TR]);
                    self.insert_html(tag);
                    self.mode = Mode::InCell;
                    self.insert_marker();
                    None
                }
                "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => {
                    self.close_row().then_some(tag)
                }
                _ => self.start_in_table(tag),
            },
            Mode::InCell => match name {
                "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                    self.close_cell();
                    Some(tag)
                }
                _ => self.start_in_body(tag),
            },
            Mode::InTemplate => {
                let mode = match name {
                    "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style"
                    | "template" | "title" => return self.start_in_head(tag),
                    "caption" | "colgroup" | "tbody" | "tfoot" | "thead" => Mode::InTable,
                    "col" => Mode::InColumnGroup,
                    "tr" => Mode::InTableBody,
                    "td" | "th" => Mode::InRow,
                    _ => Mode::InBody,
                };
                self.template_modes.pop();
                self.template_modes.push(mode);
                self.mode = mode;
                Some(tag)
            }
            Mode::AfterBody | Mode::AfterAfterBody => {
                self.error("start tag after the body");
                self.mode = Mode::InBody;
                Some(tag)
            }
            Mode::InFrameset => match name {
                "frameset" => {
                    self.insert_html(tag);
                    None
                }
                "frame" => {
                    self.insert_void(tag);
                    None
                }
                "noframes" => self.start_in_head(tag),
                _ => self.ignore("start tag not allowed in a frameset"),
            },
            Mode::AfterFrameset | Mode::AfterAfterFrameset => match name {
                "noframes" => self.start_in_head(tag),
                _ => self.ignore("start tag after a frameset"),
            },
        }
    }

    fn ignore(&mut self, error: &'static str) -> Option<Tag> {
        self.error(error);
        None
    }

    fn start_in_head(&mut self, tag: Tag) -> Option<Tag> {
        match tag.name.as_str() {
            "base" | "basefont" | "bgsound" | "link" => self.insert_void(tag),
            "meta" => {
                let encoding = match tag.attribute("charset").and_then(Encoding::for_label) {
                    Some(encoding) => Some(encoding),
                    None if tag.attribute("http-equiv").is_some_and(|v| v.eq_ignore_ascii_case("content-type")) => {
                        tag.attribute("content").and_then(encoding_in_content)
                    }
                    None => None,
                };
                self.insert_void(tag);
                if self.context.is_none() {
                    self.step = encoding.map(|e| Step::Encoding(declared(e)));
                }
            }
            "title" => self.insert_text_element(tag, TextMode::Rcdata),
            "noscript" if !self.options.scripting => {
                self.insert_html(tag);
                self.mode = Mode::InHeadNoscript;
            }
            "noscript" | "noframes" | "style" => self.insert_text_element(tag, TextMode::Rawtext),
            "script" => self.insert_text_element(tag, TextMode::ScriptData),
            "template" => self.start_template(tag),
            "head" => self.error("a second head"),
            _ => {
                self.leave_head_mode(Mode::InHead);
                return Some(tag);
            }
        }
        None
    }

    fn start_template(&mut self, tag: Tag) {
        self.insert_marker();
        self.frameset_ok = false;
        self.mode = Mode::InTemplate;
        self.template_modes.push(Mode::InTemplate);
        let host = self.open.last().filter(|entry| self.open.first() != Some(*entry));
        let host = host.map(|entry| self.element(entry).node.clone());
        let has = |name: &str| tag.attribute(name).is_some();
        let is = |name: &str, value: &str| tag.attribute(name).is_some_and(|v| v.eq_ignore_ascii_case(value));
        let open = is("shadowrootmode", "open");
        let init = (self.options.shadow_roots && (open || is("shadowrootmode", "closed"))).then(|| ShadowInit {
            open,
            delegates_focus: has("shadowrootdelegatesfocus"),
            serializable: has("shadowrootserializable"),
            clonable: has("shadowrootclonable"),
            manual_slots: is("shadowrootslotassignment", "manual"),
            no_registry: has("shadowrootcustomelementregistry"),
        });
        self.flush();
        let place = self.element_place();
        let template = self.create(&Name::TEMPLATE, Namespace::Html, tag.into(), &place);
        let contents = match (init, host) {
            (Some(init), Some(host)) => self.sink.attach_shadow(&host, &template, init, &place),
            _ => {
                self.sink.insert(&place, &template);
                self.sink.template_contents(&template)
            }
        };
        let kinds = super::kinds(Namespace::Html, &Name::TEMPLATE, &[]);
        let index = self.open_element(&Name::TEMPLATE, Namespace::Html, kinds, template, &place);
        self.elements[index as usize].contents = Some(contents);
    }

    fn start_in_body(&mut self, mut tag: Tag) -> Option<Tag> {
        let name = tag.name.clone();
        match name.as_str() {
            "html" => {
                self.error("a second html");
                if self.last(&Name::TEMPLATE) == 0 {
                    if let Some(html) = self.open.first().map(|entry| self.element(entry).node.clone()) {
                        self.sink.add_missing_attributes(&html, tag.attributes);
                    }
                }
            }
            "base" | "basefont" | "bgsound" | "link" | "meta" | "noframes" | "script" | "style" | "template"
            | "title" => return self.start_in_head(tag),
            "body" => {
                self.error("a second body");
                if let Some(body) = self.body().filter(|_| self.last(&Name::TEMPLATE) == 0) {
                    self.frameset_ok = false;
                    let body = self.element(body).node.clone();
                    self.sink.add_missing_attributes(&body, tag.attributes);
                }
            }
            "frameset" => {
                self.error("a frameset in the body");
                let body = self.body().filter(|_| self.frameset_ok)?;
                let node = self.element(body).node.clone();
                self.sink.detach(&node);
                self.pop_from(self.open.label(body));
                self.insert_html(tag);
                self.mode = Mode::InFrameset;
            }
            "address" | "article" | "aside" | "blockquote" | "center" | "details" | "dialog" | "dir" | "div" | "dl"
            | "fieldset" | "figcaption" | "figure" | "footer" | "header" | "hgroup" | "main" | "menu" | "nav"
            | "ol" | "p" | "search" | "section" | "summary" | "ul" => {
                self.close_p_in_button_scope();
                self.insert_html(tag);
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.close_p_in_button_scope();
                if HEADINGS.iter().any(|h| self.current_is(h)) {
                    self.error("a heading in a heading");
                    self.pop();
                }
                self.insert_html(tag);
            }
            "pre" | "listing" => {
                self.close_p_in_button_scope();
                self.insert_html(tag);
                self.skip_line_feed = true;
                self.frameset_ok = false;
            }
            "form" => {
                if self.form.is_some() && !self.in_template() {
                    return self.ignore("a form in a form");
                }
                self.close_p_in_button_scope();
                let index = self.insert_html(tag);
                self.remember_form(index);
            }
            "li" => {
                self.frameset_ok = false;
                self.close_item(&[Name::LI]);
                self.close_p_in_button_scope();
                self.insert_html(tag);
            }
            "dd" | "dt" => {
                self.frameset_ok = false;
                self.close_item(&[Name::DD, Name::DT]);
                self.close_p_in_button_scope();
                self.insert_html(tag);
            }
            "plaintext" => {
                self.close_p_in_button_scope();
                self.insert_html(tag);
                self.next = Next::Switch(TextMode::Plaintext);
            }
            "button" => {
                if self.in_scope(&Name::BUTTON) {
                    self.error("a button in a button");
                    self.generate_implied(None);
                    self.pop_until(&Name::BUTTON);
                }
                self.reconstruct();
                self.insert_html(tag);
                self.frameset_ok = false;
            }
            "a" => {
                if let Some(entry) = self.active_element(&Name::A) {
                    self.error("a link in a link");
                    self.give_up_active(&Name::A, entry);
                }
                self.reconstruct();
                self.insert_formatting(tag);
            }
            "b" | "big" | "code" | "em" | "font" | "i" | "s" | "small" | "strike" | "strong" | "tt" | "u" => {
                self.reconstruct();
                self.insert_formatting(tag);
            }
            "nobr" => {
                self.reconstruct();
                if self.in_scope(&Name::NOBR) {
                    self.error("a nobr in a nobr");
                    self.adoption_agency(&Name::NOBR);
                    self.reconstruct();
                }
                self.insert_formatting(tag);
            }
            "applet" | "marquee" | "object" => {
                self.reconstruct();
                self.insert_html(tag);
                self.insert_marker();
                self.frameset_ok = false;
            }
            "table" => {
                if self.quirks != QuirksMode::Quirks {
                    self.close_p_in_button_scope();
                }
                self.insert_html(tag);
                self.frameset_ok = false;
                self.mode = Mode::InTable;
            }
            "area" | "br" | "embed" | "img" | "keygen" | "wbr" => {
                self.reconstruct();
                self.insert_void(tag);
                self.frameset_ok = false;
            }
            "input" => {
                if self.context_is_select() {
                    return self.ignore("an input in a select");
                }
                self.close_select("an input in a select");
                self.reconstruct();
                self.frameset_ok &= is_hidden(&tag);
                self.insert_void(tag);
            }
            "param" | "source" | "track" => self.insert_void(tag),
            "hr" => {
                self.close_p_in_button_scope();
                if self.in_scope(&Name::SELECT) {
                    self.generate_implied(None);
                    self.check_no_option(&[Name::OPTION, Name::OPTGROUP]);
                }
                self.insert_void(tag);
                self.frameset_ok = false;
            }
            "image" => {
                self.error("an image is an img");
                tag.name = Name::IMG;
                return Some(tag);
            }
            "textarea" => {
                self.insert_text_element(tag, TextMode::Rcdata);
                self.skip_line_feed = true;
                self.frameset_ok = false;
            }
            "xmp" => {
                self.close_p_in_button_scope();
                self.reconstruct();
                self.frameset_ok = false;
                self.insert_text_element(tag, TextMode::Rawtext);
            }
            "iframe" => {
                self.frameset_ok = false;
                self.insert_text_element(tag, TextMode::Rawtext);
            }
            "noembed" => self.insert_text_element(tag, TextMode::Rawtext),
            "noscript" if self.options.scripting => self.insert_text_element(tag, TextMode::Rawtext),
            "select" => {
                if self.context_is_select() {
                    return self.ignore("a select in a select");
                }
                if !self.close_select("a select in a select") {
                    self.reconstruct();
                    self.insert_html(tag);
                    self.frameset_ok = false;
                }
            }
            "option" | "optgroup" => {
                let option = name == Name::OPTION;
                if self.in_scope(&Name::SELECT) {
                    self.generate_implied(option.then_some(&Name::OPTGROUP));
                    self.check_no_option(if option { &[Name::OPTION] } else { &[Name::OPTION, Name::OPTGROUP] });
                } else if self.current_is(&Name::OPTION) {
                    self.pop();
                }
                self.reconstruct();
                self.insert_html(tag);
            }
            "rb" | "rtc" | "rp" | "rt" => {
                let in_rtc = matches!(name.as_str(), "rp" | "rt");
                if self.in_scope(&Name::RUBY) {
                    self.generate_implied(in_rtc.then_some(&Name::RTC));
                }
                if !self.current_is(&Name::RUBY) && !(in_rtc && self.current_is(&Name::RTC)) {
                    self.error("part of a ruby outside one");
                }
                self.insert_html(tag);
            }
            "math" | "svg" => {
                self.reconstruct();
                let namespace = if name == Name::SVG { Namespace::Svg } else { Namespace::MathMl };
                self.insert_foreign(tag, namespace);
            }
            "caption" | "col" | "colgroup" | "frame" | "head" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                return self.ignore("start tag not allowed in the body");
            }
            _ => {
                self.reconstruct();
                self.insert_html(tag);
            }
        }
        None
    }

    /// The body element: the second on the stack, if it is one.
    fn body(&self) -> Option<u32> {
        let second = self.open.next(self.open.first()?)?;
        let element = self.element(second);
        (element.namespace == Namespace::Html && element.name == Name::BODY).then_some(second)
    }

    /// The form pointer is the form just made, but not inside a template.
    fn remember_form(&mut self, index: u32) {
        if !self.in_template() {
            self.form = Some(self.elements[index as usize].node.clone());
            self.form_element = index;
        }
    }

    /// `<li>` closes the item it is in, `<dd>` and `<dt>` either of the two.
    fn close_item(&mut self, names: &[Name]) {
        let found = names.iter().map(|n| (self.last(n), n)).max_by_key(|(label, _)| *label);
        let Some((label, name)) = found.filter(|(label, _)| *label > 0) else { return };
        if label < self.open.last_label(SPECIAL_STRICT) {
            return;
        }
        self.generate_implied(Some(name));
        if !self.current_is(name) {
            self.error("item closed with other elements open");
        }
        self.pop_until(name);
    }

    fn context_is_select(&self) -> bool {
        self.context.as_ref().is_some_and(|(c, _)| c.namespace == Namespace::Html && c.name == Name::SELECT)
    }

    /// Closes the select in scope. False if there is none.
    fn close_select(&mut self, error: &'static str) -> bool {
        let open = self.in_scope(&Name::SELECT);
        if open {
            self.error(error);
            self.pop_until(&Name::SELECT);
        }
        open
    }

    fn check_no_option(&mut self, names: &[Name]) {
        if names.iter().any(|n| self.in_scope(n)) {
            self.error("an option left open");
        }
    }

    fn insert_foreign(&mut self, mut tag: Tag, namespace: Namespace) {
        if namespace == Namespace::MathMl {
            foreign::adjust_mathml_attributes(&mut tag.attributes);
        } else {
            foreign::adjust_svg_attributes(&mut tag.attributes);
        }
        foreign::adjust_foreign_attributes(&mut tag.attributes);
        let (name, closed) = (tag.name.clone(), tag.self_closing);
        self.insert_element(&name, namespace, tag.into());
        if closed {
            if namespace == Namespace::Svg && name == Name::SCRIPT {
                self.end_svg_script();
            } else {
                self.pop();
            }
        }
    }

    fn start_in_table(&mut self, tag: Tag) -> Option<Tag> {
        match tag.name.as_str() {
            "caption" => {
                self.clear_to(&[Name::TABLE]);
                self.insert_marker();
                self.insert_html(tag);
                self.mode = Mode::InCaption;
            }
            "colgroup" => {
                self.clear_to(&[Name::TABLE]);
                self.insert_html(tag);
                self.mode = Mode::InColumnGroup;
            }
            "col" => {
                self.clear_to(&[Name::TABLE]);
                self.insert_implied(Name::COLGROUP);
                self.mode = Mode::InColumnGroup;
                return Some(tag);
            }
            "tbody" | "tfoot" | "thead" => {
                self.clear_to(&[Name::TABLE]);
                self.insert_html(tag);
                self.mode = Mode::InTableBody;
            }
            "td" | "th" | "tr" => {
                self.clear_to(&[Name::TABLE]);
                self.insert_implied(Name::TBODY);
                self.mode = Mode::InTableBody;
                return Some(tag);
            }
            "table" => {
                self.error("a table in a table");
                if self.in_table_scope(&Name::TABLE) {
                    self.pop_until(&Name::TABLE);
                    self.reset_mode();
                    return Some(tag);
                }
            }
            "style" | "script" | "template" => return self.start_in_head(tag),
            "input" if is_hidden(&tag) => {
                self.error("an input in a table");
                self.insert_void(tag);
            }
            "form" => {
                self.error("a form in a table");
                if self.form.is_none() || self.in_template() {
                    let index = self.insert_html(tag);
                    self.remember_form(index);
                    self.pop();
                }
            }
            _ => {
                self.error("start tag not allowed in a table");
                return self.fostered(|this| this.start_in_body(tag));
            }
        }
        None
    }

    /// Closes the caption. False if none is open.
    fn close_caption(&mut self) -> bool {
        if !self.in_table_scope(&Name::CAPTION) {
            self.error("no caption to close");
            return false;
        }
        self.generate_implied(None);
        if !self.current_is(&Name::CAPTION) {
            self.error("caption closed with other elements open");
        }
        self.pop_until(&Name::CAPTION);
        self.clear_to_marker();
        self.mode = Mode::InTable;
        true
    }

    fn leave_column_group(&mut self) -> bool {
        if !self.current_is(&Name::COLGROUP) {
            self.error("not allowed in a column group");
            return false;
        }
        self.pop();
        self.mode = Mode::InTable;
        true
    }

    fn close_table_body(&mut self) -> bool {
        if !TABLE_BODIES.iter().any(|n| self.in_table_scope(n)) {
            self.error("no table body to close");
            return false;
        }
        self.clear_to(&TABLE_BODIES);
        self.pop();
        self.mode = Mode::InTable;
        true
    }

    fn close_row(&mut self) -> bool {
        if !self.in_table_scope(&Name::TR) {
            self.error("no row to close");
            return false;
        }
        self.clear_to(&[Name::TR]);
        self.pop();
        self.mode = Mode::InTableBody;
        true
    }

    fn close_cell(&mut self) {
        self.generate_implied(None);
        if !self.current_is(&Name::TD) && !self.current_is(&Name::TH) {
            self.error("cell closed with other elements open");
        }
        let label = self.last_any(&[Name::TD, Name::TH]);
        if label > 0 {
            self.pop_from(label);
        }
        self.clear_to_marker();
        self.mode = Mode::InRow;
    }

    // ---- End tags ----

    fn end_tag(&mut self, mode: Mode, tag: Tag) -> Option<Tag> {
        let name = tag.name.clone();
        let name = name.as_str();
        match mode {
            Mode::Initial => {
                self.leave_head_mode(mode);
                Some(tag)
            }
            Mode::BeforeHtml | Mode::BeforeHead => match name {
                "head" | "body" | "html" | "br" => {
                    self.leave_head_mode(mode);
                    Some(tag)
                }
                // "In head" deals with `</template>` by looking for one: there is none.
                _ => self.ignore("end tag before the head"),
            },
            Mode::InHead => match name {
                "head" | "body" | "html" | "br" => {
                    self.leave_head_mode(mode);
                    (name != "head").then_some(tag)
                }
                "template" => self.end_template(),
                _ => self.ignore("end tag not allowed in the head"),
            },
            Mode::InHeadNoscript => match name {
                "noscript" => {
                    self.pop();
                    self.mode = Mode::InHead;
                    None
                }
                "br" => {
                    self.leave_head_mode(mode);
                    Some(tag)
                }
                _ => self.ignore("end tag not allowed in a noscript in the head"),
            },
            Mode::AfterHead => match name {
                "template" => self.end_template(),
                "body" | "html" | "br" => {
                    self.leave_head_mode(mode);
                    Some(tag)
                }
                _ => self.ignore("end tag after the head"),
            },
            Mode::InBody => self.end_in_body(tag),
            Mode::Text | Mode::InTableText => {
                let script = self.current().filter(|e| e.name == Name::SCRIPT).map(|e| e.node.clone());
                self.pop();
                self.mode = self.original_mode;
                if let Some(script) = script {
                    self.step = Some(Step::Script { script, svg: false });
                }
                None
            }
            Mode::InTable => self.end_in_table(tag),
            Mode::InCaption => match name {
                "caption" => {
                    self.close_caption();
                    None
                }
                "table" => self.close_caption().then_some(tag),
                "body" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                    self.ignore("end tag not allowed in a caption")
                }
                _ => self.end_in_body(tag),
            },
            Mode::InColumnGroup => match name {
                "colgroup" => {
                    self.leave_column_group();
                    None
                }
                "col" => self.ignore("end tag of a col"),
                "template" => self.end_template(),
                _ => self.leave_column_group().then_some(tag),
            },
            Mode::InTableBody => match name {
                "tbody" | "tfoot" | "thead" => {
                    if !self.in_table_scope(&tag.name) {
                        return self.ignore("no table body to close");
                    }
                    self.close_table_body();
                    None
                }
                "table" => self.close_table_body().then_some(tag),
                "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" | "tr" => {
                    self.ignore("end tag not allowed in a table body")
                }
                _ => self.end_in_table(tag),
            },
            Mode::InRow => match name {
                "tr" => {
                    self.close_row();
                    None
                }
                "table" => self.close_row().then_some(tag),
                "tbody" | "tfoot" | "thead" => {
                    if !self.in_table_scope(&tag.name) {
                        return self.ignore("no table body to close");
                    }
                    self.close_row().then_some(tag)
                }
                "body" | "caption" | "col" | "colgroup" | "html" | "td" | "th" => {
                    self.ignore("end tag not allowed in a row")
                }
                _ => self.end_in_table(tag),
            },
            Mode::InCell => match name {
                "td" | "th" => {
                    if !self.in_table_scope(&tag.name) {
                        return self.ignore("no cell to close");
                    }
                    self.generate_implied(None);
                    if !self.current_is(&tag.name) {
                        self.error("cell closed with other elements open");
                    }
                    self.pop_until(&tag.name);
                    self.clear_to_marker();
                    self.mode = Mode::InRow;
                    None
                }
                "body" | "caption" | "col" | "colgroup" | "html" => self.ignore("end tag not allowed in a cell"),
                "table" | "tbody" | "tfoot" | "thead" | "tr" => {
                    if !self.in_table_scope(&tag.name) {
                        return self.ignore("end tag for an element that is not open");
                    }
                    self.close_cell();
                    Some(tag)
                }
                _ => self.end_in_body(tag),
            },
            Mode::InTemplate => match name {
                "template" => self.end_template(),
                _ => self.ignore("end tag not allowed in a template"),
            },
            Mode::AfterBody => match name {
                "html" => {
                    if self.context.is_some() {
                        return self.ignore("end tag of html in a fragment");
                    }
                    self.mode = Mode::AfterAfterBody;
                    None
                }
                _ => {
                    self.error("end tag after the body");
                    self.mode = Mode::InBody;
                    Some(tag)
                }
            },
            Mode::InFrameset => match name {
                "frameset" if self.open.len() > 1 => {
                    self.pop();
                    if self.context.is_none() && !self.current_is(&Name::FRAMESET) {
                        self.mode = Mode::AfterFrameset;
                    }
                    None
                }
                _ => self.ignore("end tag not allowed in a frameset"),
            },
            Mode::AfterFrameset => match name {
                "html" => {
                    self.mode = Mode::AfterAfterFrameset;
                    None
                }
                _ => self.ignore("end tag after a frameset"),
            },
            Mode::AfterAfterBody => {
                self.error("end tag after the body");
                self.mode = Mode::InBody;
                Some(tag)
            }
            Mode::AfterAfterFrameset => self.ignore("end tag after a frameset"),
        }
    }

    fn end_template(&mut self) -> Option<Tag> {
        if self.last(&Name::TEMPLATE) == 0 {
            return self.ignore("no template to close");
        }
        self.generate_implied_thoroughly();
        if !self.current_is(&Name::TEMPLATE) {
            self.error("template closed with other elements open");
        }
        self.pop_until(&Name::TEMPLATE);
        self.clear_to_marker();
        self.template_modes.pop();
        self.reset_mode();
        None
    }

    fn end_in_body(&mut self, mut tag: Tag) -> Option<Tag> {
        let name = tag.name.clone();
        match name.as_str() {
            "template" => return self.end_template(),
            "body" | "html" => {
                if !self.in_scope(&Name::BODY) {
                    return self.ignore("no body to close");
                }
                self.check_all_closed();
                self.mode = Mode::AfterBody;
                return (name == Name::HTML).then_some(tag);
            }
            "address" | "article" | "aside" | "blockquote" | "button" | "center" | "details" | "dialog" | "dir"
            | "div" | "dl" | "fieldset" | "figcaption" | "figure" | "footer" | "header" | "hgroup" | "listing"
            | "main" | "menu" | "nav" | "ol" | "pre" | "search" | "section" | "select" | "summary" | "ul" => {
                self.close_in_scope(&name, None);
            }
            "form" if self.in_template() => {
                self.close_in_scope(&name, None);
            }
            "form" => {
                self.form = None;
                let index = std::mem::replace(&mut self.form_element, NONE);
                let entry = if index == NONE { NONE } else { self.elements[index as usize].open };
                if entry == NONE || self.open.label(entry) < self.open.last_label(super::SCOPE) {
                    return self.ignore("no form to close");
                }
                // The entry stays right: a form is not closed by what is implied.
                self.generate_implied(None);
                if self.open.last() != Some(entry) {
                    self.error("form closed with other elements open");
                }
                self.remove_open(entry);
            }
            "p" => {
                if !self.in_button_scope(&Name::P) {
                    self.error("no p to close");
                    self.insert_implied(Name::P);
                }
                self.close_p();
            }
            "li" => {
                if !self.in_list_scope(&Name::LI) {
                    return self.ignore("no li to close");
                }
                self.close_in_scope(&name, Some(&name));
            }
            "dd" | "dt" => {
                self.close_in_scope(&name, Some(&name));
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let label = self.last_any(&HEADINGS);
                if label == 0 || label < self.open.last_label(super::SCOPE) {
                    return self.ignore("no heading to close");
                }
                self.generate_implied(None);
                if !self.current_is(&name) {
                    self.error("heading closed by another's end tag, or with other elements open");
                }
                self.pop_from(label);
            }
            "a" | "b" | "big" | "code" | "em" | "font" | "i" | "nobr" | "s" | "small" | "strike" | "strong" | "tt"
            | "u" => self.adoption_agency(&name),
            "applet" | "marquee" | "object" => {
                if self.close_in_scope(&name, None) {
                    self.clear_to_marker();
                }
            }
            "br" => {
                self.error("end tag of a br");
                tag.attributes.clear();
                tag.had_duplicate_attributes = false;
                return self.start_in_body(tag);
            }
            _ => self.any_other_end_tag(&name),
        }
        None
    }

    /// Closes the element of this name in scope, with all inside it. False if there is none.
    fn close_in_scope(&mut self, name: &Name, except: Option<&Name>) -> bool {
        if !self.in_scope(name) {
            self.error("end tag for an element that is not open");
            return false;
        }
        self.generate_implied(except);
        if !self.current_is(name) {
            self.error("end tag with other elements open");
        }
        self.pop_until(name);
        true
    }

    fn end_in_table(&mut self, tag: Tag) -> Option<Tag> {
        match tag.name.as_str() {
            "table" => {
                if !self.in_table_scope(&Name::TABLE) {
                    return self.ignore("no table to close");
                }
                self.pop_until(&Name::TABLE);
                self.reset_mode();
                None
            }
            "body" | "caption" | "col" | "colgroup" | "html" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr" => {
                self.ignore("end tag not allowed in a table")
            }
            "template" => self.end_template(),
            _ => {
                self.error("end tag not allowed in a table");
                self.fostered(|this| this.end_in_body(tag))
            }
        }
    }

    // ---- Foreign content ----

    fn foreign<'a>(&mut self, token: Token<'a>) -> Again<'a> {
        match token {
            Token::StartTag(mut tag) => {
                if breaks_out(&tag) {
                    self.error("an HTML element in foreign content");
                    return self.leave_foreign(Token::StartTag(tag));
                }
                let (namespace, _) = self.adjusted_current()?;
                if namespace == Namespace::Svg {
                    if let Some(name) = foreign::svg_tag(&tag.name) {
                        tag.name = name;
                    }
                }
                self.insert_foreign(tag, namespace);
                None
            }
            Token::EndTag(tag) if matches!(tag.name.as_str(), "br" | "p") => {
                self.error("end tag of an HTML element in foreign content");
                self.leave_foreign(Token::EndTag(tag))
            }
            Token::EndTag(tag) => self.foreign_end_tag(tag).map(Token::EndTag),
            Token::Doctype(_) => {
                self.error("unexpected doctype");
                None
            }
            // Comments and processing instructions go where they are.
            token => self.by_mode(Mode::InBody, token),
        }
    }

    fn leave_foreign<'a>(&mut self, token: Token<'a>) -> Again<'a> {
        self.pop_from(self.open.last_label(HTML_OR_POINT) + 1);
        self.by_mode(self.mode, token)
    }

    fn foreign_end_tag(&mut self, tag: Tag) -> Option<Tag> {
        let is_svg_script = |e: &super::Element<S::Node>| e.namespace == Namespace::Svg && e.name == Name::SCRIPT;
        if tag.name == Name::SCRIPT && self.current().is_some_and(is_svg_script) {
            self.end_svg_script();
            return None;
        }
        if self.open.len() <= 1 {
            return self.ignore("end tag for an element that is not open");
        }
        // The foreign elements from here up to the nearest HTML one are looked through, then HTML's rules tell.
        let html = self.open.last_label(HTML);
        let found = self.name_slot(&tag.name, false).map_or(0, |slot| self.open.last_label(slot));
        debug_assert!(self.name_slot(&tag.name, false).is_none_or(|slot| slot >= FOREIGN));
        if self.current().is_some_and(|e| e.name.lower() != tag.name) {
            self.error("end tag with other elements open");
        }
        if found > html {
            self.pop_from(found);
            return None;
        }
        self.by_mode(self.mode, Token::EndTag(tag)).and_then(|token| match token {
            Token::EndTag(tag) => Some(tag),
            _ => None,
        })
    }

    fn end_svg_script(&mut self) {
        let script = self.current().map(|e| e.node.clone());
        self.pop();
        self.step = script.map(|script| Step::Script { script, svg: true });
    }
}

/// Start tags that end foreign content.
fn breaks_out(tag: &Tag) -> bool {
    match tag.name.as_str() {
        "b" | "big" | "blockquote" | "body" | "br" | "center" | "code" | "dd" | "div" | "dl" | "dt" | "em" | "embed"
        | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "head" | "hr" | "i" | "img" | "li" | "listing" | "menu"
        | "meta" | "nobr" | "ol" | "p" | "pre" | "ruby" | "s" | "small" | "span" | "strong" | "strike" | "sub"
        | "sup" | "table" | "tt" | "u" | "ul" | "var" => true,
        "font" => ["color", "face", "size"].iter().any(|name| tag.attribute(name).is_some()),
        _ => false,
    }
}
