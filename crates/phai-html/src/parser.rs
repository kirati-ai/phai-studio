//! The tokenizer and the tree builder together, with the text waiting for them: what `document.write` puts in the
//! middle (13.2.3.5, "insertion point"), stopping at scripts, giving up.

use std::collections::VecDeque;

use crate::sink::TreeSink;
use crate::tokenizer::{TextMode, Tokenizer};
use crate::tree::{Context, Options, Step, TreeBuilder};

/// Text in, calls to a `TreeSink` out.
///
/// ```text
/// parser.push(text);
/// loop {
///     match parser.run() {
///         Step::NeedsInput => break,            // push more, or end()
///         Step::Script { script, .. } => {
///             parser.open_insertion_point();
///             // run the script; its document.write(text) is: parser.push(text); parser.run() (again as here)
///             parser.close_insertion_point();
///         }
///         Step::Encoding(_) | Step::Yield => {}
///     }
/// }
/// ```
pub struct Parser<S: TreeSink> {
    tokenizer: Tokenizer,
    builder: TreeBuilder<S>,
    /// The text not read yet. The first is the page; each insertion point open has one of its own before the rest.
    inputs: Vec<VecDeque<String>>,
    /// How much of the first piece of the last input is read.
    read: usize,
    aborted: bool,
}

impl<S: TreeSink> Parser<S> {
    pub fn new(sink: S, options: Options) -> Parser<S> {
        Self::with(TreeBuilder::new(sink, options), TextMode::Data)
    }

    /// For a fragment, as `innerHTML` is set. The nodes are the children of the `<html>` element made in the sink's
    /// document.
    pub fn fragment(sink: S, options: Options, context: Context<S::Node>) -> Parser<S> {
        let (builder, mode) = TreeBuilder::fragment(sink, options, context);
        Self::with(builder, mode)
    }

    fn with(builder: TreeBuilder<S>, mode: TextMode) -> Parser<S> {
        let mut tokenizer = Tokenizer::new();
        tokenizer.set_mode(mode);
        Parser { tokenizer, builder, inputs: vec![VecDeque::new()], read: 0, aborted: false }
    }

    pub fn sink(&self) -> &S {
        &self.builder.sink
    }

    pub fn sink_mut(&mut self) -> &mut S {
        &mut self.builder.sink
    }

    pub fn builder(&self) -> &TreeBuilder<S> {
        &self.builder
    }

    pub fn into_sink(self) -> S {
        self.builder.sink
    }

    /// The line being read, from 1.
    pub fn line(&self) -> u32 {
        self.tokenizer.position().line
    }

    /// Reads everything from here on as text (a `text/plain` page, inside the `<pre>` already pushed).
    pub fn set_plaintext(&mut self) {
        self.tokenizer.set_mode(TextMode::Plaintext);
    }

    /// Adds text: at the innermost insertion point if one is open (what `document.write` does), otherwise at the
    /// end of the page.
    pub fn push(&mut self, text: impl Into<String>) {
        let text = text.into();
        if let Some(input) = self.inputs.last_mut().filter(|_| !text.is_empty() && !self.aborted) {
            input.push_back(text);
        }
    }

    /// Adds text at the end of the page, whatever insertion points are open: what the network brings while a
    /// script runs.
    pub fn push_at_end(&mut self, text: impl Into<String>) {
        let text = text.into();
        if let Some(input) = self.inputs.first_mut().filter(|_| !text.is_empty() && !self.aborted) {
            input.push_back(text);
        }
    }

    /// True if there is nothing left to read, at any insertion point.
    pub fn is_empty(&self) -> bool {
        self.inputs.iter().all(VecDeque::is_empty)
    }

    /// A script is about to run: what it writes comes before all that is still to be read.
    pub fn open_insertion_point(&mut self) {
        self.put_back_rest();
        self.inputs.push(VecDeque::new());
    }

    /// The script is done. What it wrote and is not read yet stays in front.
    pub fn close_insertion_point(&mut self) {
        self.put_back_rest();
        if self.inputs.len() > 1 {
            let mut written = self.inputs.pop().unwrap_or_default();
            if let Some(input) = self.inputs.last_mut() {
                while let Some(text) = written.pop_back() {
                    input.push_front(text);
                }
            }
        }
    }

    pub fn has_insertion_point(&self) -> bool {
        self.inputs.len() > 1
    }

    /// Only the input in use may have its first piece half read.
    fn put_back_rest(&mut self) {
        let read = std::mem::take(&mut self.read);
        if read > 0 {
            if let Some(first) = self.inputs.last_mut().and_then(VecDeque::front_mut) {
                first.drain(..read);
            }
        }
    }

    /// Reads the text at the innermost insertion point, or the page if none is open, until it is used up or there
    /// is something for the caller to do.
    pub fn run(&mut self) -> Step<S::Node> {
        while let Some(text) = self.inputs.last_mut().and_then(VecDeque::pop_front) {
            let (read, paused) = self.tokenizer.feed(&mut self.builder, &text[self.read..]);
            self.read += read;
            if self.read < text.len() {
                if let Some(input) = self.inputs.last_mut() {
                    input.push_front(text);
                }
            } else {
                self.read = 0;
            }
            if paused {
                if let Some(step) = self.builder.take_step() {
                    return step;
                }
            }
        }
        // The caller may look at the tree now.
        self.builder.flush();
        Step::NeedsInput
    }

    /// The end of the page. Call it when `run` says `NeedsInput` and no more will come: what is open is closed.
    pub fn end(&mut self) {
        if !self.aborted && !self.builder.is_done() {
            self.tokenizer.end(&mut self.builder);
        }
    }

    /// Gives up ("abort a parser"): the text left is dropped, and no node is made any more.
    pub fn abort(&mut self) {
        self.aborted = true;
        self.read = 0;
        self.inputs.iter_mut().for_each(VecDeque::clear);
        self.builder.stop();
    }
}
