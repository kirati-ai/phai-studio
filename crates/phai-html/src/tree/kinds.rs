//! What kinds of element the tree builder tells apart (13.2.4.2, 13.2.6, 13.2.6.3).

use crate::names::{Attribute, Name, Namespace};

/// A set of kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Kinds(u16);

impl Kinds {
    pub const HTML: Kinds = Kinds(1);
    /// Ends "in scope".
    pub const SCOPE: Kinds = Kinds(2);
    pub const SPECIAL: Kinds = Kinds(4);
    /// Special, but not `address`, `div` or `p`.
    pub const SPECIAL_STRICT: Kinds = Kinds(8);
    /// Closed by "generate implied end tags".
    pub const IMPLIED: Kinds = Kinds(16);
    /// Closed by "generate all implied end tags thoroughly".
    pub const IMPLIED_THOROUGHLY: Kinds = Kinds(32);
    /// May be open at `</body>` and at the end.
    pub const CLOSED_BY_BODY: Kinds = Kinds(64);
    /// Content in it that does not belong in a table goes before the table.
    pub const FOSTERS: Kinds = Kinds(128);
    /// A MathML text integration point.
    pub const MATH_TEXT: Kinds = Kinds(256);
    /// An HTML integration point.
    pub const HTML_POINT: Kinds = Kinds(512);
    pub const ANNOTATION_XML: Kinds = Kinds(1024);

    /// True if one of `other`'s is among these.
    pub fn any(self, other: Kinds) -> bool {
        self.0 & other.0 != 0
    }
}

impl std::ops::BitOr for Kinds {
    type Output = Kinds;
    fn bitor(self, other: Kinds) -> Kinds {
        Kinds(self.0 | other.0)
    }
}

pub(super) fn kinds(namespace: Namespace, name: &Name, attributes: &[Attribute]) -> Kinds {
    let boundary = Kinds::SCOPE | Kinds::SPECIAL | Kinds::SPECIAL_STRICT;
    match namespace {
        Namespace::Html => html(name),
        Namespace::MathMl => match name.as_str() {
            "mi" | "mo" | "mn" | "ms" | "mtext" => boundary | Kinds::MATH_TEXT,
            "annotation-xml" => {
                let html = attributes.iter().any(|a| {
                    a.name == Name::ENCODING
                        && (a.value.eq_ignore_ascii_case("text/html")
                            || a.value.eq_ignore_ascii_case("application/xhtml+xml"))
                });
                boundary | Kinds::ANNOTATION_XML | if html { Kinds::HTML_POINT } else { Kinds(0) }
            }
            _ => Kinds(0),
        },
        Namespace::Svg => match name.as_str() {
            "foreignObject" | "desc" | "title" => boundary | Kinds::HTML_POINT,
            _ => Kinds(0),
        },
        _ => Kinds(0),
    }
}

fn html(name: &Name) -> Kinds {
    let special = Kinds::HTML | Kinds::SPECIAL | Kinds::SPECIAL_STRICT;
    let implied = Kinds::IMPLIED | Kinds::IMPLIED_THOROUGHLY | Kinds::CLOSED_BY_BODY;
    let thoroughly = Kinds::IMPLIED_THOROUGHLY;
    match name.as_str() {
        "applet" | "marquee" | "object" | "select" | "template" => special | Kinds::SCOPE,
        "html" => special | Kinds::SCOPE | Kinds::CLOSED_BY_BODY,
        "body" => special | Kinds::CLOSED_BY_BODY,
        "table" => special | Kinds::SCOPE | Kinds::FOSTERS,
        "caption" => special | Kinds::SCOPE | thoroughly,
        "td" | "th" => special | Kinds::SCOPE | thoroughly | Kinds::CLOSED_BY_BODY,
        "tbody" | "tfoot" | "thead" | "tr" => special | thoroughly | Kinds::CLOSED_BY_BODY | Kinds::FOSTERS,
        "colgroup" => special | thoroughly,
        "dd" | "dt" | "li" => special | implied,
        "p" => Kinds::HTML | Kinds::SPECIAL | implied,
        "optgroup" | "option" | "rb" | "rp" | "rt" | "rtc" => Kinds::HTML | implied,
        "address" | "div" => Kinds::HTML | Kinds::SPECIAL,
        "area" | "article" | "aside" | "base" | "basefont" | "bgsound" | "blockquote" | "br" | "button" | "center"
        | "col" | "details" | "dir" | "dl" | "embed" | "fieldset" | "figcaption" | "figure" | "footer" | "form"
        | "frame" | "frameset" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "head" | "header" | "hgroup" | "hr"
        | "iframe" | "img" | "input" | "keygen" | "link" | "listing" | "main" | "menu" | "meta" | "nav" | "noembed"
        | "noframes" | "noscript" | "ol" | "param" | "plaintext" | "pre" | "script" | "search" | "section"
        | "source" | "style" | "summary" | "textarea" | "title" | "track" | "ul" | "wbr" | "xmp" => special,
        _ => Kinds::HTML,
    }
}
