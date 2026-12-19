//! Writing HTML (13.3 "Serializing HTML fragments"). Whoever has the tree walks it and calls these in order;
//! `Document` does so for its own.

use crate::names::Namespace;
use crate::sink::ShadowInit;

/// An element that has no end tag and no content.
pub fn is_void(name: &str) -> bool {
    matches!(
        name,
        "area"
            | "base"
            | "basefont"
            | "bgsound"
            | "br"
            | "col"
            | "embed"
            | "frame"
            | "hr"
            | "img"
            | "input"
            | "keygen"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

/// An attribute to write.
#[derive(Clone, Copy, Debug)]
pub struct WriteAttribute<'a> {
    pub namespace: Namespace,
    /// The local name; with `Namespace::None` this may also be a qualified name of a namespace not known here.
    pub name: &'a str,
    pub value: &'a str,
}

/// Writes HTML.
#[derive(Debug, Default)]
pub struct HtmlWriter {
    out: String,
    /// What is in `<noscript>` is text, as it is where scripts run.
    scripting: bool,
    /// For each element open: is its text written as it is, and how long its name is.
    open: Vec<(bool, u32)>,
    /// The names of the open elements, one after another.
    names: String,
}

impl HtmlWriter {
    pub fn new(scripting: bool) -> HtmlWriter {
        HtmlWriter { scripting, ..Default::default() }
    }

    pub fn finish(self) -> String {
        self.out
    }

    fn is_raw(&self, namespace: Namespace, name: &str) -> bool {
        namespace == Namespace::Html
            && match name {
                "style" | "script" | "xmp" | "iframe" | "noembed" | "noframes" | "plaintext" => true,
                "noscript" => self.scripting,
                _ => false,
            }
    }

    /// The element whose children alone are written: it decides how text right in it is written.
    pub fn inside(&mut self, namespace: Namespace, name: &str) {
        let raw = self.is_raw(namespace, name);
        self.open.push((raw, 0));
    }

    /// A start tag. `is` is the element's "is value". Answers false if the element can have no content: then go on
    /// with its next sibling, without `end_element`.
    pub fn start_element<'a>(
        &mut self,
        namespace: Namespace,
        name: &str,
        is: Option<&str>,
        attributes: impl IntoIterator<Item = WriteAttribute<'a>>,
    ) -> bool {
        self.out.push('<');
        self.out.push_str(name);
        let is_at = self.out.len();
        let mut has_is = false;
        for a in attributes {
            self.out.push(' ');
            self.out.push_str(match a.namespace {
                Namespace::Xml => "xml:",
                Namespace::XmlNs if a.name != "xmlns" => "xmlns:",
                Namespace::XLink => "xlink:",
                _ => "",
            });
            has_is |= a.namespace == Namespace::None && a.name == "is";
            self.out.push_str(a.name);
            self.out.push_str("=\"");
            escape(&mut self.out, a.value, true);
            self.out.push('"');
        }
        if let Some(is) = is.filter(|_| !has_is) {
            let mut text = String::from(" is=\"");
            escape(&mut text, is, true);
            text.push('"');
            self.out.insert_str(is_at, &text);
        }
        self.out.push('>');
        // The standard asks for the "element type", which is HTML's: an SVG `<image>`... has an end tag.
        if namespace == Namespace::Html && is_void(name) {
            return false;
        }
        self.open.push((self.is_raw(namespace, name), name.len() as u32));
        self.names.push_str(name);
        true
    }

    pub fn end_element(&mut self) {
        if let Some((_, length)) = self.open.pop() {
            let at = self.names.len() - length as usize;
            self.out.push_str("</");
            self.out.push_str(&self.names[at..]);
            self.out.push('>');
            self.names.truncate(at);
        }
    }

    /// The `<template shadowrootmode>` of a shadow root, which comes before its host's children. End it with
    /// `end_element`.
    pub fn start_shadow_root(&mut self, init: ShadowInit) {
        self.out.push_str("<template shadowrootmode=\"");
        self.out.push_str(if init.open { "open" } else { "closed" });
        self.out.push('"');
        for (set, text) in [
            (init.delegates_focus, " shadowrootdelegatesfocus=\"\""),
            (init.serializable, " shadowrootserializable=\"\""),
            (init.manual_slots, " shadowrootslotassignment=\"manual\""),
            (init.clonable, " shadowrootclonable=\"\""),
            (init.no_registry, " shadowrootcustomelementregistry=\"\""),
        ] {
            if set {
                self.out.push_str(text);
            }
        }
        self.out.push('>');
        self.open.push((false, 8));
        self.names.push_str("template");
    }

    pub fn text(&mut self, text: &str) {
        if self.open.last().is_some_and(|(raw, _)| *raw) {
            self.out.push_str(text);
        } else {
            escape(&mut self.out, text, false);
        }
    }

    pub fn comment(&mut self, data: &str) {
        self.out.push_str("<!--");
        self.out.push_str(data);
        self.out.push_str("-->");
    }

    pub fn processing_instruction(&mut self, target: &str, data: &str) {
        self.out.push_str("<?");
        self.out.push_str(target);
        self.out.push(' ');
        self.out.push_str(data);
        self.out.push_str("?>");
    }

    pub fn doctype(&mut self, name: &str) {
        self.out.push_str("<!DOCTYPE ");
        self.out.push_str(name);
        self.out.push('>');
    }
}

/// "Escaping a string", in attribute mode or not.
pub fn escape(out: &mut String, text: &str, attribute: bool) {
    let mut from = 0;
    for (at, c) in text.char_indices() {
        let with = match c {
            '&' => "&amp;",
            '\u{A0}' => "&nbsp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' if attribute => "&quot;",
            _ => continue,
        };
        out.push_str(&text[from..at]);
        out.push_str(with);
        from = at + c.len_utf8();
    }
    out.push_str(&text[from..]);
}
