//! Shared by the tests of trees: html5lib's way of writing one down.
#![allow(dead_code)]

use phai_html::{Document, Namespace, NodeData, NodeId};

/// The tree under `top`, as the `#document` part of html5lib's tests.
pub fn dump(document: &Document, top: NodeId) -> String {
    let mut out = String::new();
    let mut todo: Vec<(Option<NodeId>, usize, &'static str)> = Vec::new();
    let push = |todo: &mut Vec<_>, node: NodeId, depth: usize| {
        let children: Vec<NodeId> = document.children(node).collect();
        todo.extend(children.into_iter().rev().map(|n| (Some(n), depth, "")));
    };
    push(&mut todo, top, 0);
    while let Some((node, depth, label)) = todo.pop() {
        let indent = "  ".repeat(depth);
        let mut line = |text: &str| out.push_str(&format!("| {indent}{text}\n"));
        let Some(node) = node else {
            line(label);
            continue;
        };
        match document.data(node) {
            NodeData::Element(e) => {
                let prefix = match e.namespace {
                    Namespace::Svg => "svg ",
                    Namespace::MathMl => "math ",
                    _ => "",
                };
                line(&format!("<{prefix}{}>", e.name));
                let mut attributes: Vec<(Vec<u16>, String)> = e
                    .attributes
                    .iter()
                    .map(|a| {
                        let prefix = match a.namespace {
                            Namespace::XLink => "xlink ",
                            Namespace::Xml => "xml ",
                            Namespace::XmlNs => "xmlns ",
                            _ => "",
                        };
                        let name = format!("{prefix}{}", a.name);
                        (name.encode_utf16().collect(), format!("{name}=\"{}\"", a.value))
                    })
                    .collect();
                attributes.sort();
                for (_, text) in attributes {
                    line(&format!("  {text}"));
                }
                push(&mut todo, node, depth + 1);
                for (inner, label) in [(e.template_contents, "content"), (e.shadow_root, "#shadow-root")] {
                    if let Some(inner) = inner {
                        push(&mut todo, inner, depth + 2);
                        todo.push((None, depth + 1, label));
                    }
                }
            }
            NodeData::Text(text) => line(&format!("\"{text}\"")),
            NodeData::Comment(data) => line(&format!("<!-- {data} -->")),
            NodeData::ProcessingInstruction { target, data } => line(&format!("<?{target} {data}?>")),
            NodeData::Doctype { name, public_id, system_id } => {
                if public_id.is_empty() && system_id.is_empty() {
                    line(&format!("<!DOCTYPE {name}>"));
                } else {
                    line(&format!("<!DOCTYPE {name} \"{public_id}\" \"{system_id}\">"));
                }
            }
            NodeData::Document | NodeData::Fragment | NodeData::ShadowRoot(_) => {}
        }
    }
    out
}

/// A deterministic source of numbers (xorshift).
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 11) % n as u64) as usize
    }
}
