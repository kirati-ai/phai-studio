//! Reads a page in whatever encoding it is in, prints its title and its links, takes the scripts out and writes it
//! again in UTF-8.
//!
//! `cargo run --example clean -- page.html > clean.html`

use phai_html::{Document, NodeId};

fn main() -> std::io::Result<()> {
    let bytes = match std::env::args().nth(1) {
        Some(path) => std::fs::read(path)?,
        None => "<!DOCTYPE html><meta charset=windows-874><title>ไผ่</title><p onclick=x()>สวัสดี <a href=/th>ชาว<b>โลก</a><script>x()</script>"
            .bytes()
            .collect(),
    };
    let mut page = Document::parse_bytes(&bytes);

    eprintln!("{} ({})", page.title().unwrap_or_default(), page.encoding.map_or("", |e| e.name()));
    for link in page.elements(page.root(), "a") {
        eprintln!("{} -> {}", page.text(link), page.attribute(link, "href").unwrap_or(""));
    }

    let scripts: Vec<NodeId> = page.elements(page.root(), "script").collect();
    for script in scripts {
        page.detach(script);
    }
    let all: Vec<NodeId> = page.descendants(page.root()).collect();
    for node in all {
        if let Some(element) = page.element_mut(node) {
            element.attributes.retain(|a| !a.name.starts_with("on"));
        }
    }
    println!("{}", page.to_html());
    Ok(())
}
