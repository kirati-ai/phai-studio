//! What a DOM gives so that the parser can build its tree in it.

use crate::names::{Attribute, Name, Namespace};
use crate::tokenizer::ParseError;

/// The document's mode, which the doctype decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum QuirksMode {
    #[default]
    NoQuirks,
    LimitedQuirks,
    Quirks,
}

/// Where a node goes (the standard's "insertion location").
#[derive(Clone, Debug, PartialEq)]
pub enum Place<Node> {
    /// Last in this node.
    Inside(Node),
    /// Right before `table` in the parent it has now; last in `otherwise` if it has none. This is foster
    /// parenting: only the DOM knows whether a script took the table away. (If that parent is a template
    /// element, the place is last in its template contents.)
    BeforeTable { table: Node, otherwise: Node },
}

/// An element to make.
#[derive(Debug)]
pub struct NewElement<'a, Node> {
    pub name: Name,
    pub namespace: Namespace,
    pub attributes: Vec<Attribute>,
    /// The tag wrote an attribute twice (what Content Security Policy's nonces ask).
    pub had_duplicate_attributes: bool,
    /// The line its tag ends in, from 1.
    pub line: u32,
    /// Where it will go (the standard's "intended parent"): its node document, and its custom element registry.
    pub place: &'a Place<Node>,
}

/// What `<template shadowrootmode>` says of the shadow root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShadowInit {
    /// `closed` if false.
    pub open: bool,
    pub delegates_focus: bool,
    pub serializable: bool,
    pub clonable: bool,
    /// `shadowrootslotassignment="manual"`.
    pub manual_slots: bool,
    /// `shadowrootcustomelementregistry`: its registry is null, to be given later.
    pub no_registry: bool,
}

/// The DOM's side of the parser. The parser calls these in order, and never asks what the tree looks like: a sink
/// may do the work at once, or write it down for another thread (`record::Recorder`).
///
/// The rules of the DOM stay the DOM's, and where the standard says "then return" or "ignore", so does the sink:
/// - a node put into a place leaves the parent it had;
/// - nothing is put into a node that is inside it, nor a second element into a document;
/// - a node put into a document is text only by mistake, and dropped.
pub trait TreeSink {
    /// A reference to a node: an index, a counted pointer.
    type Node: Clone + PartialEq;

    /// The document itself.
    fn document(&mut self) -> Self::Node;

    /// Makes an element with its attributes; `insert` puts it in the tree after.
    fn create_element(&mut self, element: NewElement<'_, Self::Node>) -> Self::Node;

    /// The template contents of a `<template>` just made.
    fn template_contents(&mut self, template: &Self::Node) -> Self::Node;

    fn insert(&mut self, place: &Place<Self::Node>, node: &Self::Node);

    /// Puts text in a place: onto the end of the text node right before it, or in a new one.
    fn insert_text(&mut self, place: &Place<Self::Node>, text: &str);

    fn insert_comment(&mut self, place: &Place<Self::Node>, data: String);

    fn insert_processing_instruction(&mut self, place: &Place<Self::Node>, target: String, data: String);

    /// Puts the doctype in the document (a missing name or identifier is empty).
    fn append_doctype(&mut self, name: String, public_id: String, system_id: String);

    fn set_quirks_mode(&mut self, _mode: QuirksMode) {}

    /// A second `<html>` or `<body>` tag: the attributes the element does not have yet.
    fn add_missing_attributes(&mut self, element: &Self::Node, attributes: Vec<Attribute>);

    /// Takes a node out of its parent, if it has one.
    fn detach(&mut self, node: &Self::Node);

    /// Moves all children of one node to the end of another.
    fn move_children(&mut self, from: &Self::Node, to: &Self::Node);

    /// Attaches a declarative shadow root to `host`, and gives what becomes `template`'s contents: the shadow
    /// root. If `host` cannot have one (it has one already, it is not a kind that may), puts `template` in
    /// `place` instead, and gives its template contents.
    fn attach_shadow(
        &mut self,
        host: &Self::Node,
        template: &Self::Node,
        init: ShadowInit,
        place: &Place<Self::Node>,
    ) -> Self::Node;

    /// `element`, a form control just made and about to go to `place`, belongs to `form`, if the two are in the
    /// same tree.
    fn associate_form(&mut self, _element: &Self::Node, _form: &Self::Node, _place: &Place<Self::Node>) {}

    /// The text ended inside this `<script>`: it must never run.
    fn script_already_started(&mut self, _script: &Self::Node) {}

    /// The element is closed: its children are parsed (what `<option>`, `<style>`, `<object>` and others wait
    /// for).
    fn popped(&mut self, _element: &Self::Node) {}

    /// True to make the parser stop after the next tag (`Step::Yield`): a long page in steps.
    fn should_yield(&self) -> bool {
        false
    }

    fn wants_errors(&self) -> bool {
        false
    }

    fn error(&mut self, _error: ParseError) {}
}
