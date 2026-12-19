//! Phai's HTML parser, written from the WHATWG HTML and Encoding Standards.
//!
//! The simple way in is [`Document`]: HTML in (text, or bytes in any encoding of the web), a tree out, HTML again.
//!
//! ```
//! use phai_html::Document;
//!
//! let mut page = Document::parse("<title>สวัสดี</title><p>ไผ่ <b>งาม");
//! assert_eq!(page.title().as_deref(), Some("สวัสดี"));
//! let p = page.elements(page.root(), "p").next().unwrap();
//! assert_eq!(page.text(p), "ไผ่ งาม");
//! page.element_mut(p).unwrap().set_attribute("lang", "th");
//! assert_eq!(page.outer_html(p), "<p lang=\"th\">ไผ่ <b>งาม</b></p>");
//! ```
//!
//! A program with a DOM of its own implements [`TreeSink`] and drives a [`Parser`]: in pieces as they arrive,
//! stopping at scripts, with `document.write`. Below that are the [`tokenizer`] and the [`encoding`]s alone, and
//! [`writer::HtmlWriter`], which writes any tree as HTML.

#![forbid(unsafe_code)]

mod document;
pub mod encoding;
mod entities_table;
mod names;
mod parser;
pub mod record;
mod sink;
pub mod tokenizer;
mod tree;
pub mod writer;

pub use document::{Document, Element, NodeData, NodeId};
pub use names::{Attribute, Name, Namespace};
pub use parser::Parser;
pub use sink::{NewElement, Place, QuirksMode, ShadowInit, TreeSink};
pub use tokenizer::{ParseError, Position};
pub use tree::{Context, Options, Step, TreeBuilder};
