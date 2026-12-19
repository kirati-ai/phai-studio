//! Hard input: deep, wide, misnested, unclosed, cut anywhere, random. Every one must end, quickly, in the same tree
//! however it is cut. PHAI_FUZZ_ROUNDS makes the random part longer.

mod common;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use common::{dump, Random};
use phai_html::record::{replay, Recorder, DOCUMENT};
use phai_html::{Context, Document, NodeData, NodeId, Options, Parser, Step};

/// Doubling a page may double the time, not square it. Sizes are such that a square would take minutes.
fn quick<T>(what: &str, then: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = then();
    let time = start.elapsed();
    println!("{what}: {time:?}");
    assert!(time < Duration::from_secs(20), "{what} took {time:?}");
    result
}

fn parse(html: &str) -> Document {
    Document::parse(html)
}

#[test]
fn deep() {
    // 200,000 was tried on 2026-12-19 (45 s in a debug build); the default keeps the suite short.
    let n: usize = std::env::var("PHAI_HTML_DEEP").ok().and_then(|n| n.parse().ok()).unwrap_or(30_000);
    for (open, close) in [
        ("<div>", "</div>"),
        ("<b>", "</b>"),
        ("<span>", "</span>"),
        ("<x-y>", "</x-y>"),
        ("<svg>", "</svg>"),
        ("<math><mi>", ""),
        ("<svg><desc>", "</desc></svg>"),
        ("<template>", "</template>"),
        ("<ul><li>", "</ul>"),
        ("<dl><dd>", ""),
        ("<button>", ""),
        ("<object>", "</object>"),
        ("<ruby><rt>", "</rt>"),
        ("<table><tr><td>", "</table>"),
        ("<table><caption>", ""),
        ("<select><option>", ""),
        ("<a><div>", "</a>"),
        ("<div shadowrootmode=open><template shadowrootmode=open>", ""),
    ] {
        let html = open.repeat(n) + "x" + &close.repeat(n);
        quick(open, || {
            let document = parse(&html);
            assert!(document.text(document.root()).len() <= 1);
            let written = document.to_html();
            // What is in a shadow root is not written.
            assert!(written.len() >= n || open.contains("shadowrootmode"));
        });
    }
}

/// Things that walk the stack of open elements in the standard, done again and again at great depth.
#[test]
fn deep_and_asked_again() {
    const N: usize = 60_000;
    for (first, again) in [
        ("<span>", "<p>"),
        ("<span>", "</p>"),
        ("<span>", "<li>"),
        ("<div>", "<dd>"),
        ("<div>", "</li>"),
        ("<div>", "</nosuch>"),
        ("<div>", "</h1>"),
        ("<div>", "<input>"),
        ("<div>", "<table><tr><td></table>"),
        ("<div>", "<template></template>"),
        ("<div>", "<table>x</table>"),
        ("<svg><g>", "</nosuch>"),
        ("<svg><g>", "<p></p><svg>"),
        ("<b><p>", "</b>"),
        ("<b><div>", "</b>"),
        ("<div>", "<b><p></b></p>"),
        ("<a><div>", "<a>"),
        ("<nobr><div>", "<nobr>"),
        ("<form><div>", "</form><form>"),
        ("<table><tr><td>", "</p>"),
        ("<table><tr><td>", "<form>"),
        ("<template>", "<a>x"),
        ("<button><p>", "<button>"),
    ] {
        let html = first.repeat(N) + &again.repeat(N);
        quick(&format!("{first}, then {again}"), || parse(&html));
    }
}

#[test]
fn wide_and_long() {
    const N: usize = 300_000;
    // Attributes: many, the same, and long.
    let many: String = (0..N).map(|i| format!(" a{i}=v")).collect();
    let document = quick("many attributes", || parse(&format!("<p{many} a7=x>")));
    let p = document.elements(document.root(), "p").next().unwrap();
    assert_eq!(document.element(p).unwrap().attributes.len(), N);
    assert_eq!(document.attribute(p, "a7"), Some("v"));
    quick("the same attribute", || parse(&format!("<p{}>", " a=1".repeat(N))));
    let long = "ไผ่&amp;".repeat(N);
    let document = quick("a long value", || parse(&format!("<p title=\"{long}\">")));
    let p = document.elements(document.root(), "p").next().unwrap();
    assert_eq!(document.attribute(p, "title").unwrap().len(), N * 10);
    // Text of every kind, and unfinished things at the end.
    for part in ["&", "&amp", "&notit;", "&#x", "&#1114112;", "<", "</", "<!", "<!-", "<!--", "--", "\0", "\r\n", "]]>"] {
        for (before, after) in [("", ""), ("<!--", ""), ("<textarea>", ""), ("<script>", ""), ("<a b='", ""), ("<table>", "")] {
            quick(&format!("{before}{part:?}..."), || parse(&format!("{before}{}{after}", part.repeat(N / 10))));
        }
    }
    quick("script data escaped", || parse(&("<script><!--<script>".to_string() + &"</script x-->".repeat(N))));
    quick("one long name", || parse(&format!("<{}>x", "y".repeat(N * 10))));
    quick("one long doctype", || parse(&format!("<!DOCTYPE {0} PUBLIC '{0}' '{0}'>", "y".repeat(N * 10))));
    quick("a frameset ignored", || parse(&"<frameset><frame>x".repeat(N)));
}

/// Formatting elements never closed are opened again in every paragraph (the standard's own square): bounded.
#[test]
fn formatting_without_end() {
    const N: usize = 30_000;
    let fonts: String = (0..N).map(|i| format!("<font color={i}>")).collect();
    for again in ["<p>x", "</p>x", "<table><tr><td>x</table>x", "<b>", "</font>"] {
        let html = format!("<p>{fonts}{}", again.repeat(N));
        let document = quick(&format!("30,000 fonts, then {again}"), || parse(&html));
        let made = document.elements(document.root(), "font").count();
        assert!(made < 8_000_000, "{again}: {made}");
    }
    // An ordinary page is far under the bound: all twenty are opened again, by the standard.
    let fonts: String = (0..20).map(|i| format!("<font color={i}>")).collect();
    let document = parse(&format!("<p>{fonts}{}", "<p>x".repeat(1000)));
    assert_eq!(document.elements(document.root(), "font").count(), 20 * 1001);
    // Noah's Ark: no more than three the same.
    let document = parse(&format!("<p>{}<p>x", "<b>".repeat(1000)));
    assert_eq!(document.elements(document.root(), "b").count(), 1003);
    // The order of the attributes does not count; their values do.
    let document = parse("<p><b a=1 c=2><b c=2 a=1><b a=1 c=2><b c=2 a=1><b a=1 c=3><p>x");
    assert_eq!(document.elements(document.root(), "b").count(), 5 + 4);
}

#[test]
fn limit_on_depth() {
    let options = Options { max_depth: Some(512), ..Options::default() };
    let html = "<div>".repeat(5000) + "x<p>y" + &"</div>".repeat(5000) + "z";
    let document = Document::parse_with(&html, options);
    let depth = |mut node: NodeId| {
        let mut depth = 0;
        while let Some(parent) = document.parent(node) {
            node = parent;
            depth += 1;
        }
        depth
    };
    assert!(document.descendants(document.root()).map(depth).max().unwrap() <= 514);
    assert_eq!(document.elements(document.root(), "div").count(), 5000);
    assert_eq!(document.text(document.root()), "xyz");
    // Not a word differs under the limit.
    let html = "<table><b>".repeat(100);
    assert_eq!(Document::parse_with(&html, options).to_html(), parse(&html).to_html());
}

const PARTS: &[&str] = &[
    "a", "b", "x", "p", "div", "table", "tr", "td", "th", "tbody", "caption", "colgroup", "col", "select", "option", "optgroup",
    "input", "button", "form", "li", "ul", "dd", "dt", "h1", "h2", "font", "nobr", "i", "em", "object", "template", "svg", "math",
    "mi", "mo", "annotation-xml", "foreignObject", "desc", "title", "style", "script", "textarea", "xmp", "noscript", "iframe", "pre",
    "br", "hr", "image", "img", "html", "head", "body", "frameset", "frame", "noframes", "plaintext", "ruby", "rt", "rp", "rb", "rtc",
    "marquee", "applet", "meta", "base", "span", "address", "g", "mglyph", "malignmark", "keygen", "search", "dialog", "details",
];

fn random_page(random: &mut Random) -> String {
    let mut html = String::new();
    for _ in 0..random.below(60) + 1 {
        let name = PARTS[random.below(PARTS.len())];
        match random.below(24) {
            0..=9 => {
                html.push('<');
                html.push_str(name);
                for _ in 0..random.below(3) {
                    html.push_str(
                        [
                            " a=1", " b='ไผ่&amp;'", " type=hidden", " shadowrootmode=open", " color", " encoding=text/html",
                            " xlink:href=#", " definitionurl=x", " a=2 a=3", " / ", " viewbox=\"0\"", " =x", " q=&notit",
                        ][random.below(13)],
                    );
                }
                html.push_str(["", "", "", "/"][random.below(4)]);
                html.push_str(if random.below(40) == 0 { "" } else { ">" });
            }
            10..=15 => {
                html.push_str("</");
                html.push_str(name);
                html.push('>');
            }
            16..=18 => html.push_str(["ไ", "x", " ", "\n", "\r\n", "\r", "\0", "\u{C}", "น้ำ", "🎋", "\u{FFFD}", "\u{1}"][random.below(12)]),
            19 => html.push_str(
                ["&amp;", "&am", "&notit;", "&#65", "&#x0;", "&#xD800;", "&", "&;", "&ThickSpace;", "&#", "&#x", "&nGtv", "&not"]
                    [random.below(13)],
            ),
            20 => html.push_str(
                ["<!--", "-->", "--!>", "<!-->", "<!--->", "<!-- x -->", "<!--<!--", "<", "</", "</>", "<>", "<!", "<!x"]
                    [random.below(13)],
            ),
            21 => html.push_str(["<![CDATA[", "]]>", "]", "<?x y?>", "<?", "<?xml z>", "<!DOCTYPE html>", "<!doctypo", "<!DOCTYPE"][random.below(9)]),
            22 => html.push_str(["<!DOCTYPE html PUBLIC \"", "<!DOCTYPE a SYSTEM 'b'>", "\"", "'", ">", "/>", "="][random.below(7)]),
            _ => html.push_str(["<script><!--", "<script></script>", "</script>", "<title>", "</title>", "<b><p></b>", "<a><table><a>"][random.below(7)]),
        }
    }
    html
}

const CONTEXTS: &[&str] = &[
    "div", "table", "tbody", "tr", "td", "select", "template", "html", "head", "body", "frameset", "colgroup", "caption", "title", "script",
    "noscript", "option", "plaintext",
];

/// Checks of one tree that hold for every page: links agree both ways, no text beside text, none empty.
fn check(document: &Document, html: &str) {
    let mut tops = vec![document.root()];
    while let Some(top) = tops.pop() {
        for node in std::iter::once(top).chain(document.descendants(top)) {
            let mut previous = None;
            for child in document.children(node) {
                assert_eq!(document.parent(child), Some(node));
                assert_eq!(document.previous_sibling(child), previous);
                if let (NodeData::Text(text), before) = (document.data(child), previous) {
                    assert!(!text.is_empty());
                    assert!(
                        !before.is_some_and(|b| matches!(document.data(b), NodeData::Text(_))) || html.contains('<'),
                        "{html:?}"
                    );
                }
                previous = Some(child);
            }
            assert_eq!(document.last_child(node), previous);
            if let Some(e) = document.element(node) {
                tops.extend(e.template_contents);
                tops.extend(e.shadow_root);
            }
        }
    }
}

/// Random pages: the same tree whole, in random pieces, character by character, and through the recorder; writing it
/// never panics, and what is written parses.
#[test]
fn random_pages() {
    let rounds = std::env::var("PHAI_FUZZ_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(4000u64);
    for round in 0..rounds {
        let mut random = Random(0x1234_5678_9ABC_DEF1 ^ (round + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let html = random_page(&mut random);
        let options = Options {
            scripting: random.below(2) == 0,
            max_depth: (random.below(4) == 0).then(|| random.below(12) + 1),
            ..Options::default()
        };
        let context = (random.below(3) == 0).then(|| {
            let mut context = Context::html(CONTEXTS[random.below(CONTEXTS.len())]);
            if random.below(4) == 0 {
                context.form = Some(Document::new().root());
            }
            context
        });
        let mut texts = Vec::new();
        for way in 0..4 {
            let finish = |parser: &mut Parser<Document>| {
                while parser.run() != Step::NeedsInput {}
            };
            let document = if way == 3 {
                through_recorder(&html, options, context.clone(), &mut random)
            } else {
                let mut parser = match &context {
                    Some(context) => Parser::fragment(Document::new(), options, context.clone()),
                    None => Parser::new(Document::new(), options),
                };
                let mut rest = html.as_str();
                while !rest.is_empty() {
                    let length = match way {
                        0 => rest.len(),
                        1 => rest.chars().next().unwrap().len_utf8(),
                        _ => {
                            let mut length = random.below(rest.len()) + 1;
                            while !rest.is_char_boundary(length) {
                                length += 1;
                            }
                            length
                        }
                    };
                    parser.push(&rest[..length]);
                    finish(&mut parser);
                    rest = &rest[length..];
                }
                parser.end();
                parser.into_sink()
            };
            check(&document, &html);
            texts.push(dump(&document, document.root()));
            if way == 0 {
                let written = document.to_html();
                Document::parse(&written);
            }
        }
        for way in 1..4 {
            assert!(texts[way] == texts[0], "round {round}, way {way}: {html:?}\n{}\n---\n{}", texts[0], texts[way]);
        }
    }
}

fn through_recorder(html: &str, options: Options, context: Option<Context<NodeId>>, random: &mut Random) -> Document {
    let mut document = Document::new();
    let mut nodes = HashMap::from([(DOCUMENT, document.root())]);
    let recorder = Recorder::new(random.below(5) + 1, 10);
    let mut parser = match context {
        Some(context) => {
            let context = Context {
                name: context.name,
                namespace: context.namespace,
                attributes: context.attributes,
                form: context.form.map(|_| 5),
                quirks: context.quirks,
            };
            Parser::fragment(recorder, options, context)
        }
        None => Parser::new(recorder, options),
    };
    parser.push(html);
    loop {
        let step = parser.run();
        for operation in parser.sink_mut().take() {
            replay(operation, &mut document, &mut nodes);
        }
        // What the parser will not name again is forgotten.
        let mut live: Vec<u64> = parser.builder().live_nodes().copied().collect();
        live.push(DOCUMENT);
        nodes.retain(|id, _| live.contains(id));
        if step == Step::NeedsInput {
            break;
        }
    }
    parser.end();
    for operation in parser.sink_mut().take() {
        replay(operation, &mut document, &mut nodes);
    }
    document
}

/// Bytes cut inside characters, with the encoding changed on the way.
#[test]
fn bytes() {
    let mut page = b"<!DOCTYPE html>".to_vec();
    page.extend(std::iter::repeat_n(b' ', 2000));
    page.extend(b"<title>\xE4\xBC\xE8</title><meta charset=tis-620><p>\xCA\xC7\xD1\xCA\xB4\xD5");
    let document = Document::parse_bytes(&page);
    assert_eq!(document.encoding.unwrap().name(), "windows-874");
    assert_eq!(document.title().unwrap(), "ไผ่");
    assert!(document.to_html().ends_with("<p>สวัสดี</p></body></html>"));
}
