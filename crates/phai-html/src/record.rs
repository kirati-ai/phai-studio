//! A sink that writes the parser's calls down, to be done later: for a DOM that runs scripts while it is being
//! built (they may reach the parser again), or that lives on another thread than the parser.

use std::ops::Range;

use crate::names::{Attribute, Name, Namespace};
use crate::sink::{NewElement, Place, QuirksMode, ShadowInit, TreeSink};
use crate::tokenizer::ParseError;

/// A node the parser made, before it exists: the document is 0, the others count up and are never used again.
pub type RecordId = u64;

/// One call of `TreeSink`, with the same meaning. Nodes it makes are named by the id that comes with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    CreateElement {
        id: RecordId,
        name: Name,
        namespace: Namespace,
        attributes: Vec<Attribute>,
        had_duplicate_attributes: bool,
        line: u32,
        place: Place<RecordId>,
    },
    /// `contents` is the template contents of `template`.
    TemplateContents {
        template: RecordId,
        contents: RecordId,
    },
    Insert {
        place: Place<RecordId>,
        node: RecordId,
    },
    InsertText {
        place: Place<RecordId>,
        text: String,
    },
    InsertComment {
        place: Place<RecordId>,
        data: String,
    },
    InsertProcessingInstruction {
        place: Place<RecordId>,
        target: String,
        data: String,
    },
    AppendDoctype {
        name: String,
        public_id: String,
        system_id: String,
    },
    SetQuirksMode(QuirksMode),
    AddMissingAttributes {
        element: RecordId,
        attributes: Vec<Attribute>,
    },
    Detach(RecordId),
    MoveChildren {
        from: RecordId,
        to: RecordId,
    },
    /// `contents` is the shadow root, or the template contents if there can be none.
    AttachShadow {
        host: RecordId,
        template: RecordId,
        init: ShadowInit,
        place: Place<RecordId>,
        contents: RecordId,
    },
    AssociateForm {
        element: RecordId,
        form: RecordId,
        place: Place<RecordId>,
    },
    ScriptAlreadyStarted(RecordId),
    Popped(RecordId),
    Error(ParseError),
}

/// Writes operations down. The parser yields when there are many; `take` them, do them in order with `replay` or in
/// your own way, and run it again. Do them too before running a script the parser stops at.
#[derive(Debug)]
pub struct Recorder {
    operations: Vec<Operation>,
    last: RecordId,
    many: usize,
    errors: bool,
}

/// The document's id.
pub const DOCUMENT: RecordId = 0;

impl Recorder {
    /// Yields at `many` operations. `first_free` is an id above all the host uses itself (a fragment's form).
    pub fn new(many: usize, first_free: RecordId) -> Recorder {
        Recorder { operations: Vec::new(), last: first_free.max(DOCUMENT + 1) - 1, many, errors: false }
    }

    /// Writes parse errors down too.
    pub fn with_errors(mut self) -> Recorder {
        self.errors = true;
        self
    }

    pub fn take(&mut self) -> Vec<Operation> {
        std::mem::take(&mut self.operations)
    }

    pub fn is_empty(&self) -> bool {
        self.operations.is_empty()
    }

    fn id(&mut self) -> RecordId {
        self.last += 1;
        self.last
    }

    /// The ids given so far, the document's not counted.
    pub fn ids(&self) -> Range<RecordId> {
        DOCUMENT + 1..self.last + 1
    }
}

impl TreeSink for Recorder {
    type Node = RecordId;

    fn document(&mut self) -> RecordId {
        DOCUMENT
    }

    fn create_element(&mut self, element: NewElement<'_, RecordId>) -> RecordId {
        let id = self.id();
        self.operations.push(Operation::CreateElement {
            id,
            name: element.name,
            namespace: element.namespace,
            attributes: element.attributes,
            had_duplicate_attributes: element.had_duplicate_attributes,
            line: element.line,
            place: element.place.clone(),
        });
        id
    }

    fn template_contents(&mut self, template: &RecordId) -> RecordId {
        let contents = self.id();
        self.operations.push(Operation::TemplateContents { template: *template, contents });
        contents
    }

    fn insert(&mut self, place: &Place<RecordId>, node: &RecordId) {
        self.operations.push(Operation::Insert { place: place.clone(), node: *node });
    }

    fn insert_text(&mut self, place: &Place<RecordId>, text: &str) {
        self.operations.push(Operation::InsertText { place: place.clone(), text: text.to_string() });
    }

    fn insert_comment(&mut self, place: &Place<RecordId>, data: String) {
        self.operations.push(Operation::InsertComment { place: place.clone(), data });
    }

    fn insert_processing_instruction(&mut self, place: &Place<RecordId>, target: String, data: String) {
        self.operations.push(Operation::InsertProcessingInstruction { place: place.clone(), target, data });
    }

    fn append_doctype(&mut self, name: String, public_id: String, system_id: String) {
        self.operations.push(Operation::AppendDoctype { name, public_id, system_id });
    }

    fn set_quirks_mode(&mut self, mode: QuirksMode) {
        self.operations.push(Operation::SetQuirksMode(mode));
    }

    fn add_missing_attributes(&mut self, element: &RecordId, attributes: Vec<Attribute>) {
        if !attributes.is_empty() {
            self.operations.push(Operation::AddMissingAttributes { element: *element, attributes });
        }
    }

    fn detach(&mut self, node: &RecordId) {
        self.operations.push(Operation::Detach(*node));
    }

    fn move_children(&mut self, from: &RecordId, to: &RecordId) {
        self.operations.push(Operation::MoveChildren { from: *from, to: *to });
    }

    fn attach_shadow(
        &mut self,
        host: &RecordId,
        template: &RecordId,
        init: ShadowInit,
        place: &Place<RecordId>,
    ) -> RecordId {
        let contents = self.id();
        self.operations.push(Operation::AttachShadow {
            host: *host,
            template: *template,
            init,
            place: place.clone(),
            contents,
        });
        contents
    }

    fn associate_form(&mut self, element: &RecordId, form: &RecordId, place: &Place<RecordId>) {
        self.operations.push(Operation::AssociateForm { element: *element, form: *form, place: place.clone() });
    }

    fn script_already_started(&mut self, script: &RecordId) {
        self.operations.push(Operation::ScriptAlreadyStarted(*script));
    }

    fn popped(&mut self, element: &RecordId) {
        self.operations.push(Operation::Popped(*element));
    }

    fn should_yield(&self) -> bool {
        self.operations.len() >= self.many
    }

    fn wants_errors(&self) -> bool {
        self.errors
    }

    fn error(&mut self, error: ParseError) {
        self.operations.push(Operation::Error(error));
    }
}

/// The nodes ids stand for, on the side that has the DOM. A `Vec` of them will do for a short text; a long page
/// forgets the ones the parser is done with (`TreeBuilder::live_nodes`).
pub trait Nodes<Node> {
    fn get(&self, id: RecordId) -> Node;
    fn set(&mut self, id: RecordId, node: Node);
}

impl<Node: Clone> Nodes<Node> for std::collections::HashMap<RecordId, Node> {
    fn get(&self, id: RecordId) -> Node {
        self[&id].clone()
    }

    fn set(&mut self, id: RecordId, node: Node) {
        self.insert(id, node);
    }
}

/// Does one operation in a DOM that has a `TreeSink` of its own.
pub fn replay<S: TreeSink>(operation: Operation, sink: &mut S, nodes: &mut impl Nodes<S::Node>) {
    fn at<Node>(place: Place<RecordId>, nodes: &impl Nodes<Node>) -> Place<Node> {
        match place {
            Place::Inside(node) => Place::Inside(nodes.get(node)),
            Place::BeforeTable { table, otherwise } => {
                Place::BeforeTable { table: nodes.get(table), otherwise: nodes.get(otherwise) }
            }
        }
    }
    match operation {
        Operation::CreateElement { id, name, namespace, attributes, had_duplicate_attributes, line, place } => {
            let place = &at(place, nodes);
            let element = NewElement { name, namespace, attributes, had_duplicate_attributes, line, place };
            let node = sink.create_element(element);
            nodes.set(id, node);
        }
        Operation::TemplateContents { template, contents } => {
            let node = sink.template_contents(&nodes.get(template));
            nodes.set(contents, node);
        }
        Operation::Insert { place, node } => sink.insert(&at(place, nodes), &nodes.get(node)),
        Operation::InsertText { place, text } => sink.insert_text(&at(place, nodes), &text),
        Operation::InsertComment { place, data } => sink.insert_comment(&at(place, nodes), data),
        Operation::InsertProcessingInstruction { place, target, data } => {
            sink.insert_processing_instruction(&at(place, nodes), target, data)
        }
        Operation::AppendDoctype { name, public_id, system_id } => sink.append_doctype(name, public_id, system_id),
        Operation::SetQuirksMode(mode) => sink.set_quirks_mode(mode),
        Operation::AddMissingAttributes { element, attributes } => {
            sink.add_missing_attributes(&nodes.get(element), attributes)
        }
        Operation::Detach(node) => sink.detach(&nodes.get(node)),
        Operation::MoveChildren { from, to } => sink.move_children(&nodes.get(from), &nodes.get(to)),
        Operation::AttachShadow { host, template, init, place, contents } => {
            let node = sink.attach_shadow(&nodes.get(host), &nodes.get(template), init, &at(place, nodes));
            nodes.set(contents, node);
        }
        Operation::AssociateForm { element, form, place } => {
            sink.associate_form(&nodes.get(element), &nodes.get(form), &at(place, nodes))
        }
        Operation::ScriptAlreadyStarted(node) => sink.script_already_started(&nodes.get(node)),
        Operation::Popped(node) => sink.popped(&nodes.get(node)),
        Operation::Error(error) => sink.error(error),
    }
}
