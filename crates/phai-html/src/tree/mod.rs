//! The tree builder (HTML Standard 13.2.6): tokens in, calls to a `TreeSink` out.
//!
//! It keeps its own record of every open element (name, namespace, what kind it is), so it never asks the DOM what
//! a node is, and the two lists the standard walks are kept so that what it walks for is found at once
//! (`ordered.rs`): the work grows with the page, not with its depth.

mod foreign;
mod formatting;
mod kinds;
mod modes;
mod ordered;
mod quirks;

use std::collections::HashMap;
use std::sync::Arc;

use crate::encoding::Encoding;
use crate::names::{Attribute, Name, Namespace, KNOWN_COUNT};
use crate::sink::{NewElement, Place, QuirksMode, TreeSink};
use crate::tokenizer::{Next, ParseError, Position, Tag, TextMode, Token, TokenSink};
use formatting::FormatKey;
use kinds::{kinds, Kinds};
use ordered::{Ordered, NONE};

/// How to parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Scripts run: what is in `<noscript>` is then text.
    pub scripting: bool,
    /// `<template shadowrootmode>` makes shadow roots.
    pub shadow_roots: bool,
    /// The document of an `<iframe srcdoc>`: no doctype does not mean quirks mode.
    pub srcdoc: bool,
    /// Elements nested deeper than this are put beside each other instead of inside (other browsers do so from
    /// 512 on). `None`, as in the standard: no limit. This crate bears any depth, but what reads its tree may not.
    pub max_depth: Option<usize>,
}

impl Default for Options {
    fn default() -> Options {
        Options { scripting: false, shadow_roots: true, srcdoc: false, max_depth: None }
    }
}

/// The element a fragment is parsed for (the one whose `innerHTML` is set).
#[derive(Clone, Debug)]
pub struct Context<Node> {
    pub name: Name,
    pub namespace: Namespace,
    /// Its attributes (only `encoding` of MathML's `annotation-xml` matters).
    pub attributes: Vec<Attribute>,
    /// The nearest `<form>` from it upwards, itself included.
    pub form: Option<Node>,
    /// Its document's mode.
    pub quirks: QuirksMode,
}

impl<Node> Context<Node> {
    /// An HTML element without a form around it, in a document in no-quirks mode.
    pub fn html(name: &str) -> Context<Node> {
        Context {
            name: Name::new(name),
            namespace: Namespace::Html,
            attributes: Vec::new(),
            form: None,
            quirks: QuirksMode::NoQuirks,
        }
    }
}

/// Why the parser stopped.
#[derive(Clone, Debug, PartialEq)]
pub enum Step<Node> {
    /// The text given is used up.
    NeedsInput,
    /// A script element is complete: time to run it.
    Script {
        script: Node,
        /// An SVG `<script>`.
        svg: bool,
    },
    /// The page says what encoding it is in. Only matters while that is `Confidence::Tentative`.
    Encoding(Encoding),
    /// The sink asked for a rest.
    Yield,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    InHeadNoscript,
    AfterHead,
    InBody,
    Text,
    InTable,
    InTableText,
    InCaption,
    InColumnGroup,
    InTableBody,
    InRow,
    InCell,
    InTemplate,
    AfterBody,
    InFrameset,
    AfterFrameset,
    AfterAfterBody,
    AfterAfterFrameset,
}

/// What is known of an element that is open, or in the list of active formatting elements.
#[derive(Debug)]
struct Element<Node> {
    node: Node,
    name: Name,
    namespace: Namespace,
    kinds: Kinds,
    /// Where its children go if not into itself: a template's contents, a shadow root.
    contents: Option<Node>,
    /// Where it was put, kept only from `Options::max_depth` on.
    flat_parent: Option<Node>,
    /// Its place in the stack of open elements, or `NONE`.
    open: u32,
    /// Its place in the list of active formatting elements, or `NONE`.
    active: u32,
    /// A formatting element's tag.
    format: Option<Arc<FormatKey>>,
}

// Chains of the stack of open elements: the first is by name, the others by kind.
const FOREIGN: u32 = KNOWN_COUNT as u32;
const SCOPE: u32 = 2 * KNOWN_COUNT as u32;
const SPECIAL: u32 = SCOPE + 1;
/// Special, but not `address`, `div` or `p`.
const SPECIAL_STRICT: u32 = SCOPE + 2;
/// HTML elements and the integration points.
const HTML_OR_POINT: u32 = SCOPE + 3;
const HTML: u32 = SCOPE + 4;
const SLOTS: usize = SCOPE as usize + 5;

/// The tree construction stage. Give it to a `Tokenizer` as its sink, or use `Parser`, which has both.
pub struct TreeBuilder<S: TreeSink> {
    pub sink: S,
    options: Options,
    context: Option<(Context<S::Node>, Kinds)>,
    mode: Mode,
    original_mode: Mode,
    template_modes: Vec<Mode>,
    elements: Vec<Element<S::Node>>,
    free: Vec<u32>,
    /// The stack of open elements; its values are indexes into `elements`.
    open: Ordered<6>,
    /// How many open elements an end tag `</body>` is a parse error for.
    unclosable: usize,
    /// Chains of names this crate does not know, by name and whether they are HTML.
    other_slots: HashMap<(Name, bool), u32>,
    free_slots: Vec<u32>,
    /// The list of active formatting elements; a marker's value is `NONE`.
    active: Ordered<2>,
    format_slots: HashMap<Arc<FormatKey>, u32>,
    free_format_slots: Vec<u32>,
    /// Tags seen, and elements made again for formatting: see `reconstruct`.
    tags: u64,
    remade: u64,
    head: Option<S::Node>,
    form: Option<S::Node>,
    /// The form pointer's element, or `NONE` if it is not known any more.
    form_element: u32,
    frameset_ok: bool,
    foster: bool,
    quirks: QuirksMode,
    /// The next line feed is the one after `<pre>`.
    skip_line_feed: bool,
    pending: Option<Place<S::Node>>,
    pending_text: String,
    table_text: String,
    at: Position,
    next: Next,
    step: Option<Step<S::Node>>,
    done: bool,
}

impl<S: TreeSink> TreeBuilder<S> {
    pub fn new(sink: S, options: Options) -> TreeBuilder<S> {
        TreeBuilder {
            sink,
            options,
            context: None,
            mode: Mode::Initial,
            original_mode: Mode::Initial,
            template_modes: Vec::new(),
            elements: Vec::new(),
            free: Vec::new(),
            open: Ordered::new(SLOTS),
            unclosable: 0,
            other_slots: HashMap::new(),
            free_slots: Vec::new(),
            active: Ordered::new(formatting::SLOTS),
            format_slots: HashMap::new(),
            free_format_slots: Vec::new(),
            tags: 0,
            remade: 0,
            head: None,
            form: None,
            form_element: NONE,
            frameset_ok: true,
            foster: false,
            quirks: QuirksMode::NoQuirks,
            skip_line_feed: false,
            pending: None,
            pending_text: String::new(),
            table_text: String::new(),
            at: Position { line: 1, column: 0 },
            next: Next::Continue,
            step: None,
            done: false,
        }
    }

    /// For a fragment. An `<html>` element is made in the sink's document: what is parsed is its children. Returns
    /// how the tokenizer must begin too.
    pub fn fragment(sink: S, options: Options, context: Context<S::Node>) -> (TreeBuilder<S>, TextMode) {
        let mut builder = TreeBuilder::new(sink, options);
        builder.quirks = context.quirks;
        let is_html = context.namespace == Namespace::Html;
        let mode = match context.name.as_str() {
            _ if !is_html => TextMode::Data,
            "title" | "textarea" => TextMode::Rcdata,
            "style" | "xmp" | "iframe" | "noembed" | "noframes" => TextMode::Rawtext,
            "noscript" if options.scripting => TextMode::Rawtext,
            "script" => TextMode::ScriptData,
            "plaintext" => TextMode::Plaintext,
            _ => TextMode::Data,
        };
        if is_html && context.name == Name::TEMPLATE {
            builder.template_modes.push(Mode::InTemplate);
        }
        builder.form = context.form.clone();
        let kinds = kinds(context.namespace, &context.name, &context.attributes);
        builder.context = Some((context, kinds));
        builder.insert_root(Vec::new(), false);
        builder.reset_mode();
        (builder, mode)
    }

    /// Why `token` answered `Next::Pause`, once.
    pub fn take_step(&mut self) -> Option<Step<S::Node>> {
        self.step.take()
    }

    /// The document's mode, as far as it is known.
    pub fn quirks_mode(&self) -> QuirksMode {
        self.quirks
    }

    /// All tokens have been seen.
    pub fn is_done(&self) -> bool {
        self.done
    }

    /// Puts the text held back into the tree. Needed before anything else looks at the tree.
    pub fn flush(&mut self) {
        if let Some(place) = self.pending.take() {
            self.sink.insert_text(&place, &self.pending_text);
            self.pending_text.clear();
        }
    }

    /// Closes everything: no more tokens will come.
    pub fn stop(&mut self) {
        self.flush();
        while self.open.last().is_some() {
            self.pop();
        }
        self.done = true;
    }

    /// Every node the builder may still name in a later call (a sink that numbers nodes can forget the others).
    pub fn live_nodes(&self) -> impl Iterator<Item = &S::Node> {
        let elements = self.elements.iter().filter(|e| e.open != NONE || e.active != NONE);
        elements
            .flat_map(|e| [Some(&e.node), e.contents.as_ref(), e.flat_parent.as_ref()])
            .chain([self.head.as_ref(), self.form.as_ref()])
            .flatten()
    }

    fn error(&mut self, code: &'static str) {
        if self.sink.wants_errors() {
            self.sink.error(ParseError { code, at: self.at });
        }
    }

    // ---- The stack of open elements ----

    fn element(&self, entry: u32) -> &Element<S::Node> {
        &self.elements[self.open.value(entry) as usize]
    }

    /// The current node. The stack is empty only before `<html>` and after the end.
    fn current(&self) -> Option<&Element<S::Node>> {
        self.open.last().map(|entry| self.element(entry))
    }

    fn current_is(&self, name: &Name) -> bool {
        self.current().is_some_and(|e| e.namespace == Namespace::Html && e.name == *name)
    }

    /// The namespace and kinds of the "adjusted current node".
    fn adjusted_current(&self) -> Option<(Namespace, Kinds)> {
        match &self.context {
            Some((context, kinds)) if self.open.len() == 1 => Some((context.namespace, *kinds)),
            _ => self.current().map(|e| (e.namespace, e.kinds)),
        }
    }

    fn name_slot(&self, name: &Name, html: bool) -> Option<u32> {
        match name.known() {
            Some(i) => Some(i as u32 + if html { 0 } else { FOREIGN }),
            None => self.other_slots.get(&(name.clone(), html)).copied(),
        }
    }

    fn name_slot_made(&mut self, name: &Name, html: bool) -> u32 {
        if let Some(slot) = self.name_slot(name, html) {
            return slot;
        }
        let slot = self.free_slots.pop().unwrap_or_else(|| self.open.add_slot());
        self.other_slots.insert((name.clone(), html), slot);
        slot
    }

    /// The label of the last open HTML element of a name, 0 if there is none.
    fn last(&self, name: &Name) -> u64 {
        self.name_slot(name, true).map_or(0, |slot| self.open.last_label(slot))
    }

    fn last_any(&self, names: &[Name]) -> u64 {
        names.iter().map(|n| self.last(n)).max().unwrap_or(0)
    }

    /// "Has an element in scope".
    fn in_scope(&self, name: &Name) -> bool {
        let label = self.last(name);
        label > 0 && label >= self.open.last_label(SCOPE)
    }

    fn in_button_scope(&self, name: &Name) -> bool {
        self.in_scope(name) && self.last(name) >= self.last(&Name::BUTTON)
    }

    fn in_list_scope(&self, name: &Name) -> bool {
        self.in_scope(name) && self.last(name) >= self.last_any(&[Name::OL, Name::UL])
    }

    fn in_table_scope(&self, name: &Name) -> bool {
        let label = self.last(name);
        label > 0 && label >= self.last_any(&[Name::HTML, Name::TABLE, Name::TEMPLATE])
    }

    fn in_template(&self) -> bool {
        self.last(&Name::TEMPLATE) > 0
            || self.context.as_ref().is_some_and(|(c, _)| c.namespace == Namespace::Html && c.name == Name::TEMPLATE)
    }

    fn new_element(&mut self, element: Element<S::Node>) -> u32 {
        match self.free.pop() {
            Some(index) => {
                self.elements[index as usize] = element;
                index
            }
            None => {
                self.elements.push(element);
                self.elements.len() as u32 - 1
            }
        }
    }

    /// The record of an element that is in neither list is used again.
    fn forget_if_unused(&mut self, index: u32) {
        let element = &mut self.elements[index as usize];
        if element.open == NONE && element.active == NONE {
            element.contents = None;
            element.flat_parent = None;
            element.format = None;
            if self.form_element == index {
                self.form_element = NONE;
            }
            self.free.push(index);
        }
    }

    fn slots(&mut self, index: u32) -> [u32; 6] {
        let element = &self.elements[index as usize];
        let (name, html, kinds) = (element.name.clone(), element.namespace == Namespace::Html, element.kinds);
        // A foreign element's end tag is looked for in lower case.
        let name = if html { name } else { name.lower() };
        let when = |kind: Kinds, slot: u32| if kinds.any(kind) { slot } else { NONE };
        [
            self.name_slot_made(&name, html),
            when(Kinds::SCOPE, SCOPE),
            when(Kinds::SPECIAL, SPECIAL),
            when(Kinds::SPECIAL_STRICT, SPECIAL_STRICT),
            when(Kinds::HTML | Kinds::MATH_TEXT | Kinds::HTML_POINT, HTML_OR_POINT),
            when(Kinds::HTML, HTML),
        ]
    }

    fn push(&mut self, index: u32) {
        self.push_after(self.open.last(), index);
    }

    fn push_after(&mut self, after: Option<u32>, index: u32) {
        let slots = self.slots(index);
        let entry = self.open.insert(after, index, slots);
        let element = &mut self.elements[index as usize];
        element.open = entry;
        self.unclosable += !element.kinds.any(Kinds::CLOSED_BY_BODY) as usize;
    }

    /// "Remove an element from the stack of open elements".
    fn remove_open(&mut self, entry: u32) {
        let index = self.open.value(entry);
        let name_slot = self.open.slot(entry, 0);
        self.open.remove(entry);
        let element = &mut self.elements[index as usize];
        element.open = NONE;
        self.unclosable -= !element.kinds.any(Kinds::CLOSED_BY_BODY) as usize;
        if name_slot >= SLOTS as u32 && self.open.last_of(name_slot).is_none() {
            let html = element.namespace == Namespace::Html;
            let name = if html { element.name.clone() } else { element.name.lower() };
            self.other_slots.remove(&(name, html));
            self.free_slots.push(name_slot);
        }
        self.sink.popped(&self.elements[index as usize].node);
        self.forget_if_unused(index);
    }

    fn pop(&mut self) {
        // What is closed has all its text.
        self.flush();
        if let Some(entry) = self.open.last() {
            self.remove_open(entry);
        }
    }

    /// Pops all from the element of this label on, itself included.
    fn pop_from(&mut self, label: u64) {
        while self.open.last().is_some_and(|entry| self.open.label(entry) >= label) {
            self.pop();
        }
    }

    /// "Repeatedly pop the current node off the stack until a ... has been popped".
    fn pop_until(&mut self, name: &Name) {
        let label = self.last(name);
        if label > 0 {
            self.pop_from(label);
        }
    }

    /// Pops while the current node is none of these, nor a template, nor the `<html>` at the top.
    fn clear_to(&mut self, names: &[Name]) {
        self.pop_from(self.last_any(names).max(self.last_any(&[Name::HTML, Name::TEMPLATE])) + 1);
    }

    fn generate_implied(&mut self, except: Option<&Name>) {
        while self.current().is_some_and(|e| e.kinds.any(Kinds::IMPLIED) && except.is_none_or(|n| e.name != *n)) {
            self.pop();
        }
    }

    fn generate_implied_thoroughly(&mut self) {
        while self.current().is_some_and(|e| e.kinds.any(Kinds::IMPLIED_THOROUGHLY)) {
            self.pop();
        }
    }

    fn close_p(&mut self) {
        self.generate_implied(Some(&Name::P));
        if !self.current_is(&Name::P) {
            self.error("p closed with other elements open");
        }
        self.pop_until(&Name::P);
    }

    fn close_p_in_button_scope(&mut self) {
        if self.in_button_scope(&Name::P) {
            self.close_p();
        }
    }

    /// "Reset the insertion mode appropriately". The standard walks up the stack; the last element of any of the
    /// names it looks for is the one it would stop at.
    fn reset_mode(&mut self) {
        const NAMES: [Name; 13] = [
            Name::TD,
            Name::TH,
            Name::TR,
            Name::TBODY,
            Name::THEAD,
            Name::TFOOT,
            Name::CAPTION,
            Name::COLGROUP,
            Name::TABLE,
            Name::TEMPLATE,
            Name::HEAD,
            Name::BODY,
            Name::FRAMESET,
        ];
        let found = NAMES.iter().map(|n| (self.last(n), n)).max_by_key(|(label, _)| *label);
        let (name, last) = match found {
            Some((label, name)) if label > 0 => (name.clone(), false),
            _ => match &self.context {
                Some((context, _)) if context.namespace == Namespace::Html => (context.name.clone(), true),
                Some(_) => (Name::BODY, true),
                None => (Name::HTML, true),
            },
        };
        self.mode = match name.as_str() {
            "td" | "th" if !last => Mode::InCell,
            "tr" => Mode::InRow,
            "tbody" | "thead" | "tfoot" => Mode::InTableBody,
            "caption" => Mode::InCaption,
            "colgroup" => Mode::InColumnGroup,
            "table" => Mode::InTable,
            "template" => self.template_modes.last().copied().unwrap_or(Mode::InBody),
            "head" if !last => Mode::InHead,
            "frameset" => Mode::InFrameset,
            "html" if self.head.is_none() => Mode::BeforeHead,
            "html" => Mode::AfterHead,
            _ => Mode::InBody,
        };
    }

    // ---- Creating and inserting nodes ----

    /// Where what goes into an open element goes.
    fn contents(&self, entry: u32) -> S::Node {
        let element = self.element(entry);
        element.contents.as_ref().unwrap_or(&element.node).clone()
    }

    /// "The appropriate place for inserting a node", with `target` an entry of the stack.
    fn place_in(&mut self, target: Option<u32>) -> Place<S::Node> {
        let Some(target) = target else { return Place::Inside(self.sink.document()) };
        if self.foster && self.element(target).kinds.any(Kinds::FOSTERS) {
            let slot = |name: &Name| name.known().and_then(|i| self.open.last_of(i as u32));
            let label = |entry: Option<u32>| entry.map_or(0, |entry| self.open.label(entry));
            let (table, template) = (slot(&Name::TABLE), slot(&Name::TEMPLATE));
            return match (table, template) {
                (_, Some(template)) if label(table) < self.open.label(template) => {
                    Place::Inside(self.contents(template))
                }
                (Some(table), _) => {
                    let above = self.open.previous(table).unwrap_or(table);
                    Place::BeforeTable { table: self.element(table).node.clone(), otherwise: self.contents(above) }
                }
                _ => Place::Inside(self.contents(self.open.first().unwrap_or(target))),
            };
        }
        Place::Inside(self.contents(target))
    }

    fn place(&mut self) -> Place<S::Node> {
        self.place_in(self.open.last())
    }

    /// The place for an element: as `place`, but for the limit on depth.
    fn element_place(&mut self) -> Place<S::Node> {
        if !self.foster && self.options.max_depth.is_some_and(|max| self.open.len() >= max) {
            if let Some(Element { flat_parent: Some(parent), contents: None, .. }) = self.current() {
                return Place::Inside(parent.clone());
            }
        }
        self.place()
    }

    /// "Create an element for a token".
    fn create(&mut self, name: &Name, namespace: Namespace, tag: Created, place: &Place<S::Node>) -> S::Node {
        const CONTROLS: [Name; 8] = [
            Name::BUTTON,
            Name::FIELDSET,
            Name::INPUT,
            Name::OBJECT,
            Name::OUTPUT,
            Name::SELECT,
            Name::TEXTAREA,
            Name::IMG,
        ];
        // An image belongs to its form whatever its attributes say.
        let form = self.form.clone().filter(|_| {
            namespace == Namespace::Html
                && self.context.is_none()
                && CONTROLS.contains(name)
                && (*name == Name::IMG || tag.attributes.iter().all(|a| a.name != Name::FORM))
                && !self.in_template()
        });
        let node = self.sink.create_element(NewElement {
            name: name.clone(),
            namespace,
            attributes: tag.attributes,
            had_duplicate_attributes: tag.duplicates,
            line: self.at.line,
            place,
        });
        if let Some(form) = form {
            self.sink.associate_form(&node, &form, place);
        }
        node
    }

    /// "Insert a foreign element" (HTML's too): makes it, puts it in its place and on the stack.
    fn insert_element(&mut self, name: &Name, namespace: Namespace, tag: Created) -> u32 {
        self.flush();
        let place = self.element_place();
        let kinds = kinds(namespace, name, &tag.attributes);
        let node = self.create(name, namespace, tag, &place);
        self.sink.insert(&place, &node);
        self.open_element(name, namespace, kinds, node, &place)
    }

    fn open_element(
        &mut self,
        name: &Name,
        namespace: Namespace,
        kinds: Kinds,
        node: S::Node,
        place: &Place<S::Node>,
    ) -> u32 {
        let flat_parent = match place {
            Place::Inside(parent) if self.options.max_depth.is_some_and(|max| self.open.len() + 1 >= max) => {
                Some(parent.clone())
            }
            _ => None,
        };
        let index = self.new_element(Element {
            node,
            name: name.clone(),
            namespace,
            kinds,
            contents: None,
            flat_parent,
            open: NONE,
            active: NONE,
            format: None,
        });
        self.push(index);
        index
    }

    /// "Insert an HTML element for the token".
    fn insert_html(&mut self, tag: Tag) -> u32 {
        let name = tag.name.clone();
        self.insert_element(&name, Namespace::Html, tag.into())
    }

    /// Inserts an HTML element for a start tag that was not written.
    fn insert_implied(&mut self, name: Name) -> u32 {
        self.insert_element(&name, Namespace::Html, Created { attributes: Vec::new(), duplicates: false })
    }

    /// Inserts an element that has no content: it is open for no moment.
    fn insert_void(&mut self, tag: Tag) {
        self.flush();
        let place = self.element_place();
        let name = tag.name.clone();
        let node = self.create(&name, Namespace::Html, tag.into(), &place);
        self.sink.insert(&place, &node);
        self.sink.popped(&node);
    }

    fn insert_root(&mut self, attributes: Vec<Attribute>, duplicates: bool) {
        let place = Place::Inside(self.sink.document());
        let node = self.create(&Name::HTML, Namespace::Html, Created { attributes, duplicates }, &place);
        self.sink.insert(&place, &node);
        self.open_element(&Name::HTML, Namespace::Html, kinds(Namespace::Html, &Name::HTML, &[]), node, &place);
    }

    /// "Insert a character", for a run of them.
    fn insert_text(&mut self, text: &str) {
        if text.is_empty() || self.open.last().is_none() {
            return;
        }
        let place = self.place();
        if self.pending.as_ref() != Some(&place) {
            self.flush();
            self.pending = Some(place);
        }
        self.pending_text.push_str(text);
    }

    fn set_quirks(&mut self, mode: QuirksMode) {
        self.quirks = mode;
        self.sink.set_quirks_mode(mode);
    }

    /// The generic raw text and RCDATA element parsing algorithms.
    fn insert_text_element(&mut self, tag: Tag, mode: TextMode) {
        self.insert_html(tag);
        self.next = Next::Switch(mode);
        self.original_mode = self.mode;
        self.mode = Mode::Text;
    }
}

/// What a tag says of the element made for it.
struct Created {
    attributes: Vec<Attribute>,
    duplicates: bool,
}

impl From<Tag> for Created {
    fn from(tag: Tag) -> Created {
        Created { attributes: tag.attributes, duplicates: tag.had_duplicate_attributes }
    }
}

impl<S: TreeSink> TokenSink for TreeBuilder<S> {
    fn token(&mut self, token: Token<'_>, at: Position) -> Next {
        if self.done {
            return Next::Continue;
        }
        self.at = at;
        let skip = std::mem::take(&mut self.skip_line_feed);
        if let Token::Text(text) = token {
            self.text(if skip { text.strip_prefix('\n').unwrap_or(text) } else { text });
            return Next::Continue;
        }
        self.flush();
        if self.mode == Mode::InTableText {
            self.end_table_text();
        }
        self.next = Next::Continue;
        let is_tag = matches!(token, Token::StartTag(_) | Token::EndTag(_));
        self.tags += is_tag as u64;
        self.dispatch(token);
        if self.next == Next::Continue {
            if self.step.is_none() && is_tag && self.sink.should_yield() {
                self.step = Some(Step::Yield);
            }
            if self.step.is_some() {
                return Next::Pause;
            }
        }
        self.next
    }

    fn cdata_allowed(&self) -> bool {
        self.adjusted_current().is_some_and(|(namespace, _)| namespace != Namespace::Html)
    }

    fn wants_errors(&self) -> bool {
        self.sink.wants_errors()
    }

    fn error(&mut self, error: ParseError) {
        self.sink.error(error);
    }
}
