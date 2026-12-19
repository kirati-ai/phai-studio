//! A small tree of the crate's own, for programs that only want to read, change and write HTML.

use crate::encoding::sniff::{ByteStream, Confidence, EncodingHints};
use crate::encoding::Encoding;
use crate::names::{Attribute, Name, Namespace};
use crate::parser::Parser;
use crate::sink::{NewElement, Place, QuirksMode, ShadowInit, TreeSink};
use crate::tokenizer::ParseError;
use crate::tree::{Context, Options, Step};
use crate::writer::{HtmlWriter, WriteAttribute};

/// A node of a `Document`: a number, good only with the document it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

#[derive(Clone, Debug, PartialEq)]
pub enum NodeData {
    Document,
    /// What a `<template>` holds.
    Fragment,
    ShadowRoot(ShadowInit),
    Doctype {
        name: String,
        public_id: String,
        system_id: String,
    },
    Element(Element),
    Text(String),
    Comment(String),
    ProcessingInstruction {
        target: String,
        data: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    pub name: Name,
    pub namespace: Namespace,
    pub attributes: Vec<Attribute>,
    /// A template's contents: its children are there, not under the element.
    pub template_contents: Option<NodeId>,
    pub shadow_root: Option<NodeId>,
}

impl Element {
    /// An HTML element of this name.
    pub fn is(&self, name: &str) -> bool {
        self.namespace == Namespace::Html && self.name == *name
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|a| a.namespace == Namespace::None && a.name == *name).map(|a| a.value.as_str())
    }

    pub fn set_attribute(&mut self, name: &str, value: &str) {
        match self.attributes.iter_mut().find(|a| a.namespace == Namespace::None && a.name == *name) {
            Some(a) => a.value = value.to_string(),
            None => self.attributes.push(Attribute::new(name, value)),
        }
    }

    pub fn remove_attribute(&mut self, name: &str) {
        self.attributes.retain(|a| a.namespace != Namespace::None || a.name != *name);
    }
}

#[derive(Clone, Debug)]
struct Node {
    data: NodeData,
    parent: Option<NodeId>,
    previous: Option<NodeId>,
    next: Option<NodeId>,
    first: Option<NodeId>,
    last: Option<NodeId>,
}

/// A parsed page or fragment.
#[derive(Clone, Debug)]
pub struct Document {
    nodes: Vec<Node>,
    pub quirks_mode: QuirksMode,
    /// The encoding the bytes were in, if it came from bytes.
    pub encoding: Option<Encoding>,
    /// Parse errors, if `parse_with_errors` asked for them.
    pub errors: Vec<ParseError>,
    wants_errors: bool,
}

impl Default for Document {
    fn default() -> Document {
        Document::new()
    }
}

impl Document {
    /// An empty document.
    pub fn new() -> Document {
        let mut document = Document {
            nodes: Vec::new(),
            quirks_mode: QuirksMode::NoQuirks,
            encoding: None,
            errors: Vec::new(),
            wants_errors: false,
        };
        document.add(NodeData::Document);
        document
    }

    /// Parses a page. Any text gives a tree.
    pub fn parse(html: &str) -> Document {
        Document::parse_with(html, Options::default())
    }

    pub fn parse_with(html: &str, options: Options) -> Document {
        Document::new().fill(html, options)
    }

    /// Parses a page and keeps its parse errors, in `errors`.
    pub fn parse_with_errors(html: &str, options: Options) -> Document {
        let mut document = Document::new();
        document.wants_errors = true;
        document.fill(html, options)
    }

    fn fill(self, html: &str, options: Options) -> Document {
        let mut parser = Parser::new(self, options);
        parser.push(html);
        while parser.run() != Step::NeedsInput {}
        parser.end();
        parser.into_sink()
    }

    /// Parses a page from bytes in the encoding they say they are in (UTF-8, windows-874 and all others of the
    /// web).
    pub fn parse_bytes(bytes: &[u8]) -> Document {
        Document::parse_bytes_with(bytes, EncodingHints::default(), Options::default())
    }

    pub fn parse_bytes_with(bytes: &[u8], hints: EncodingHints, options: Options) -> Document {
        let mut stream = ByteStream::new(hints);
        let mut parser = Parser::new(Document::new(), options);
        let mut text = String::new();
        stream.push(bytes, &mut text);
        stream.finish(&mut text);
        parser.push(text);
        let (encoding, mut confidence) = stream.encoding().unwrap_or((Encoding::UTF_8, Confidence::Certain));
        loop {
            match parser.run() {
                Step::NeedsInput => break,
                // "Changing the encoding while parsing": once, from the beginning.
                Step::Encoding(found) if confidence == Confidence::Tentative => {
                    if found != encoding && !encoding.is_utf16() {
                        let hints = EncodingHints { transport: Some(found), ..hints };
                        return Document::parse_bytes_with(bytes, hints, options);
                    }
                    confidence = Confidence::Certain;
                }
                _ => {}
            }
        }
        parser.end();
        let mut document = parser.into_sink();
        document.encoding = Some(encoding);
        document
    }

    /// Parses a fragment as `innerHTML` of an HTML element of the name `context` (`"body"`, `"div"`, `"tr"`...).
    /// Its nodes are the document's children.
    pub fn parse_fragment(html: &str, context: &str) -> Document {
        Document::parse_fragment_with(html, Context::html(context), Options::default())
    }

    /// `context.form` is only asked whether it is there.
    pub fn parse_fragment_with(html: &str, context: Context<NodeId>, options: Options) -> Document {
        let mut parser = Parser::fragment(Document::new(), options, context);
        parser.push(html);
        while parser.run() != Step::NeedsInput {}
        parser.end();
        let mut document = parser.into_sink();
        if let Some(root) = document.first_child(document.root()) {
            let top = document.root();
            document.detach(root);
            document.move_children(root, top);
        }
        document
    }

    // ---- Reading ----

    /// The document node.
    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn data(&self, node: NodeId) -> &NodeData {
        &self.node(node).data
    }

    pub fn data_mut(&mut self, node: NodeId) -> &mut NodeData {
        &mut self.node_mut(node).data
    }

    pub fn element(&self, node: NodeId) -> Option<&Element> {
        match self.data(node) {
            NodeData::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn element_mut(&mut self, node: NodeId) -> Option<&mut Element> {
        match self.data_mut(node) {
            NodeData::Element(element) => Some(element),
            _ => None,
        }
    }

    pub fn attribute(&self, node: NodeId, name: &str) -> Option<&str> {
        self.element(node)?.attribute(name)
    }

    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.node(node).parent
    }

    pub fn first_child(&self, node: NodeId) -> Option<NodeId> {
        self.node(node).first
    }

    pub fn last_child(&self, node: NodeId) -> Option<NodeId> {
        self.node(node).last
    }

    pub fn next_sibling(&self, node: NodeId) -> Option<NodeId> {
        self.node(node).next
    }

    pub fn previous_sibling(&self, node: NodeId) -> Option<NodeId> {
        self.node(node).previous
    }

    pub fn children(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(self.first_child(node), |n| self.next_sibling(*n))
    }

    /// The node after this one in the tree's order, without leaving `top`.
    fn following(&self, node: NodeId, top: NodeId) -> Option<NodeId> {
        self.first_child(node).or_else(|| {
            let mut node = node;
            while node != top {
                if let Some(next) = self.next_sibling(node) {
                    return Some(next);
                }
                node = self.parent(node)?;
            }
            None
        })
    }

    /// All nodes under this one, in the tree's order (not those in templates and shadow roots).
    pub fn descendants(&self, top: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::successors(self.first_child(top), move |n| self.following(*n, top))
    }

    /// The HTML elements of a name under a node, in order.
    pub fn elements<'a>(&'a self, top: NodeId, name: &'a str) -> impl Iterator<Item = NodeId> + 'a {
        self.descendants(top).filter(move |n| self.element(*n).is_some_and(|e| e.is(name)))
    }

    /// The first element whose `id` is this.
    pub fn by_id(&self, id: &str) -> Option<NodeId> {
        self.descendants(self.root()).find(|n| self.attribute(*n, "id") == Some(id))
    }

    /// All text under a node, as `textContent`.
    pub fn text(&self, top: NodeId) -> String {
        let mut text = String::new();
        for node in std::iter::once(top).chain(self.descendants(top)) {
            if let NodeData::Text(data) = self.data(node) {
                text.push_str(data);
            }
        }
        text
    }

    pub fn title(&self) -> Option<String> {
        self.elements(self.root(), "title").next().map(|n| self.text(n).split_whitespace().collect::<Vec<_>>().join(" "))
    }

    // ---- Changing ----

    /// Adds a node, in no place yet.
    pub fn create(&mut self, data: NodeData) -> NodeId {
        self.add(data)
    }

    /// An HTML element, in no place yet.
    pub fn create_html(&mut self, name: &str) -> NodeId {
        let template_contents = (name == "template").then(|| self.add(NodeData::Fragment));
        self.add(NodeData::Element(Element {
            name: Name::new(name),
            namespace: Namespace::Html,
            attributes: Vec::new(),
            template_contents,
            shadow_root: None,
        }))
    }

    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.add(NodeData::Text(text.to_string()))
    }

    /// Puts a node last in another, out of where it was. Nothing happens if it would be inside itself.
    pub fn append(&mut self, parent: NodeId, node: NodeId) {
        self.insert_before(parent, node, None);
    }

    /// Puts a node into `parent` right before its child `before`, or last.
    pub fn insert_before(&mut self, parent: NodeId, node: NodeId, before: Option<NodeId>) {
        if self.node(node).first.is_some() && self.is_inside(parent, node) || parent == node || before == Some(node) {
            return;
        }
        self.detach(node);
        let before = before.filter(|b| self.parent(*b) == Some(parent));
        let previous = match before {
            Some(before) => self.node_mut(before).previous.replace(node),
            None => self.node_mut(parent).last.replace(node),
        };
        match previous {
            Some(previous) => self.node_mut(previous).next = Some(node),
            None => self.node_mut(parent).first = Some(node),
        }
        let this = self.node_mut(node);
        (this.parent, this.previous, this.next) = (Some(parent), previous, before);
    }

    /// Takes a node out of its place. It stays in the document's memory, and may be put back.
    pub fn detach(&mut self, node: NodeId) {
        let this = self.node_mut(node);
        let (parent, previous, next) = (this.parent.take(), this.previous.take(), this.next.take());
        let Some(parent) = parent else { return };
        match previous {
            Some(previous) => self.node_mut(previous).next = next,
            None => self.node_mut(parent).first = next,
        }
        match next {
            Some(next) => self.node_mut(next).previous = previous,
            None => self.node_mut(parent).last = previous,
        }
    }

    /// Moves all children of `from` to the end of `to`.
    pub fn move_children(&mut self, from: NodeId, to: NodeId) {
        while let Some(child) = self.first_child(from) {
            self.detach(child);
            self.append(to, child);
        }
    }

    /// True if `node` is `top` or under it.
    fn is_inside(&self, node: NodeId, top: NodeId) -> bool {
        std::iter::successors(Some(node), |n| self.parent(*n)).any(|n| n == top)
    }

    fn add(&mut self, data: NodeData) -> NodeId {
        self.nodes.push(Node { data, parent: None, previous: None, next: None, first: None, last: None });
        NodeId(self.nodes.len() as u32 - 1)
    }

    fn node(&self, node: NodeId) -> &Node {
        &self.nodes[node.0 as usize]
    }

    fn node_mut(&mut self, node: NodeId) -> &mut Node {
        &mut self.nodes[node.0 as usize]
    }

    // ---- Writing ----

    /// The whole document as HTML.
    pub fn to_html(&self) -> String {
        self.inner_html(self.root())
    }

    /// What is inside a node, as HTML (`innerHTML`). Shadow roots are written if they are `serializable`.
    pub fn inner_html(&self, node: NodeId) -> String {
        let mut writer = HtmlWriter::new(false);
        let mut top = node;
        if let Some(element) = self.element(node) {
            if element.namespace == Namespace::Html && crate::writer::is_void(&element.name) {
                return String::new();
            }
            writer.inside(element.namespace, &element.name);
            top = element.template_contents.unwrap_or(node);
            if let Some(shadow) = self.written_shadow(node) {
                self.write_shadow(shadow, &mut writer);
            }
        }
        self.write(self.first_child(top), true, &mut writer);
        writer.finish()
    }

    /// A node with what is inside it, as HTML (`outerHTML`).
    pub fn outer_html(&self, node: NodeId) -> String {
        if matches!(self.data(node), NodeData::Document | NodeData::Fragment | NodeData::ShadowRoot(_)) {
            return self.inner_html(node);
        }
        let mut writer = HtmlWriter::new(false);
        self.write(Some(node), false, &mut writer);
        writer.finish()
    }

    fn written_shadow(&self, node: NodeId) -> Option<(NodeId, ShadowInit)> {
        let shadow = self.element(node)?.shadow_root?;
        match self.data(shadow) {
            NodeData::ShadowRoot(init) if init.serializable => Some((shadow, *init)),
            _ => None,
        }
    }

    fn write_shadow(&self, (shadow, init): (NodeId, ShadowInit), writer: &mut HtmlWriter) {
        writer.start_shadow_root(init);
        self.write(self.first_child(shadow), true, writer);
        writer.end_element();
    }

    /// Writes a node, and its siblings after it if `siblings`: without recursion, however deep the tree is.
    fn write(&self, first: Option<NodeId>, siblings: bool, writer: &mut HtmlWriter) {
        enum Todo {
            /// This node, and the ones after it.
            From(NodeId, bool),
            End,
        }
        let mut todo: Vec<Todo> = first.map(|n| Todo::From(n, siblings)).into_iter().collect();
        while let Some(next) = todo.pop() {
            let Todo::From(node, siblings) = next else {
                writer.end_element();
                continue;
            };
            if let Some(next) = self.next_sibling(node).filter(|_| siblings) {
                todo.push(Todo::From(next, true));
            }
            match self.data(node) {
                NodeData::Element(element) => {
                    let attributes = element.attributes.iter().map(|a| WriteAttribute {
                        namespace: a.namespace,
                        name: &a.name,
                        value: &a.value,
                    });
                    if !writer.start_element(element.namespace, &element.name, None, attributes) {
                        continue;
                    }
                    todo.push(Todo::End);
                    let top = element.template_contents.unwrap_or(node);
                    todo.extend(self.first_child(top).map(|n| Todo::From(n, true)));
                    if let Some((shadow, init)) = self.written_shadow(node) {
                        writer.start_shadow_root(init);
                        todo.push(Todo::End);
                        todo.extend(self.first_child(shadow).map(|n| Todo::From(n, true)));
                    }
                }
                NodeData::Text(text) => writer.text(text),
                NodeData::Comment(data) => writer.comment(data),
                NodeData::ProcessingInstruction { target, data } => writer.processing_instruction(target, data),
                NodeData::Doctype { name, .. } => writer.doctype(name),
                NodeData::Document | NodeData::Fragment | NodeData::ShadowRoot(_) => {}
            }
        }
    }

    // ---- Parsing into it ----

    fn resolve(&self, place: &Place<NodeId>) -> (NodeId, Option<NodeId>) {
        match place {
            Place::Inside(parent) => (*parent, None),
            Place::BeforeTable { table, otherwise } => match self.parent(*table) {
                Some(parent) => (parent, Some(*table)),
                None => (*otherwise, None),
            },
        }
    }
}

impl TreeSink for Document {
    type Node = NodeId;

    fn document(&mut self) -> NodeId {
        self.root()
    }

    fn create_element(&mut self, element: NewElement<'_, NodeId>) -> NodeId {
        self.add(NodeData::Element(Element {
            name: element.name,
            namespace: element.namespace,
            attributes: element.attributes,
            template_contents: None,
            shadow_root: None,
        }))
    }

    fn template_contents(&mut self, template: &NodeId) -> NodeId {
        let contents = self.add(NodeData::Fragment);
        if let Some(element) = self.element_mut(*template) {
            element.template_contents = Some(contents);
        }
        contents
    }

    fn insert(&mut self, place: &Place<NodeId>, node: &NodeId) {
        // The parser moves a node only when it was inside what moved: its own place is asked for after.
        self.detach(*node);
        let (parent, before) = self.resolve(place);
        if parent == self.root() && self.children(parent).any(|n| self.element(n).is_some()) {
            return;
        }
        self.insert_before(parent, *node, before);
    }

    fn insert_text(&mut self, place: &Place<NodeId>, text: &str) {
        let (parent, before) = self.resolve(place);
        if parent == self.root() {
            return;
        }
        let previous = match before {
            Some(before) => self.previous_sibling(before),
            None => self.last_child(parent),
        };
        if let Some(previous) = previous {
            if let NodeData::Text(data) = self.data_mut(previous) {
                data.push_str(text);
                return;
            }
        }
        let node = self.create_text(text);
        self.insert_before(parent, node, before);
    }

    fn insert_comment(&mut self, place: &Place<NodeId>, data: String) {
        let node = self.add(NodeData::Comment(data));
        let (parent, before) = self.resolve(place);
        self.insert_before(parent, node, before);
    }

    fn insert_processing_instruction(&mut self, place: &Place<NodeId>, target: String, data: String) {
        let node = self.add(NodeData::ProcessingInstruction { target, data });
        let (parent, before) = self.resolve(place);
        self.insert_before(parent, node, before);
    }

    fn append_doctype(&mut self, name: String, public_id: String, system_id: String) {
        let node = self.add(NodeData::Doctype { name, public_id, system_id });
        self.append(self.root(), node);
    }

    fn set_quirks_mode(&mut self, mode: QuirksMode) {
        self.quirks_mode = mode;
    }

    fn add_missing_attributes(&mut self, element: &NodeId, attributes: Vec<Attribute>) {
        if let Some(element) = self.element_mut(*element) {
            for a in attributes {
                if element.attribute(&a.name).is_none() {
                    element.attributes.push(a);
                }
            }
        }
    }

    fn detach(&mut self, node: &NodeId) {
        Document::detach(self, *node);
    }

    fn move_children(&mut self, from: &NodeId, to: &NodeId) {
        Document::move_children(self, *from, *to);
    }

    fn attach_shadow(
        &mut self,
        host: &NodeId,
        template: &NodeId,
        init: ShadowInit,
        place: &Place<NodeId>,
    ) -> NodeId {
        let may = self.element(*host).is_some_and(|e| e.shadow_root.is_none() && may_have_shadow(e));
        if !may {
            self.insert(place, template);
            return self.template_contents(template);
        }
        let shadow = self.add(NodeData::ShadowRoot(init));
        if let Some(host) = self.element_mut(*host) {
            host.shadow_root = Some(shadow);
        }
        shadow
    }

    fn wants_errors(&self) -> bool {
        self.wants_errors
    }

    fn error(&mut self, error: ParseError) {
        self.errors.push(error);
    }
}

/// "Valid shadow host name" (DOM Standard, "attach a shadow root").
fn may_have_shadow(element: &Element) -> bool {
    element.namespace == Namespace::Html
        && (is_custom_element_name(&element.name)
            || matches!(
                element.name.as_str(),
                "article"
                    | "aside"
                    | "blockquote"
                    | "body"
                    | "div"
                    | "footer"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "header"
                    | "main"
                    | "nav"
                    | "p"
                    | "section"
                    | "span"
            ))
}

fn is_custom_element_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.contains('-')
        && !matches!(
            name,
            "annotation-xml"
                | "color-profile"
                | "font-face"
                | "font-face-src"
                | "font-face-uri"
                | "font-face-format"
                | "font-face-name"
                | "missing-glyph"
        )
}
