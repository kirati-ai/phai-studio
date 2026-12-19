//! Names of tags and attributes: the ones the parser and most pages use are a number, the rest shared text.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

/// The name of an element or an attribute. Copying one and comparing two are cheap.
#[derive(Clone, PartialEq, Eq)]
pub struct Name(Repr);

#[derive(Clone, PartialEq, Eq)]
enum Repr {
    /// An index into `KNOWN`.
    Known(u16),
    /// Any other name; never one of `KNOWN`.
    Other(Arc<str>),
}

impl Name {
    pub fn new(text: &str) -> Name {
        static MAP: OnceLock<HashMap<&'static str, u16>> = OnceLock::new();
        let map = MAP.get_or_init(|| KNOWN.iter().enumerate().map(|(i, n)| (*n, i as u16)).collect());
        // The longest known name is 31 bytes: longer ones need no look.
        match map.get(text).filter(|_| text.len() < 32) {
            Some(i) => Name(Repr::Known(*i)),
            None => Name(Repr::Other(text.into())),
        }
    }

    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Known(i) => KNOWN[*i as usize],
            Repr::Other(text) => text,
        }
    }

    /// The name in ASCII lower case.
    pub(crate) fn lower(&self) -> Name {
        if self.as_str().bytes().any(|b| b.is_ascii_uppercase()) {
            Name::new(&self.as_str().to_ascii_lowercase())
        } else {
            self.clone()
        }
    }

    /// A known name's number, below `KNOWN_COUNT`.
    pub(crate) fn known(&self) -> Option<u16> {
        match self.0 {
            Repr::Known(i) => Some(i),
            Repr::Other(_) => None,
        }
    }
}

pub(crate) const KNOWN_COUNT: usize = KNOWN.len();

impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Name {
        Name::new(text)
    }
}

impl Hash for Name {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match &self.0 {
            Repr::Known(i) => state.write_u16(*i),
            Repr::Other(text) => text.hash(state),
        }
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A namespace: the three of elements, and those of attributes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Namespace {
    /// No namespace: an ordinary attribute's.
    #[default]
    None,
    Html,
    Svg,
    MathMl,
    XLink,
    Xml,
    XmlNs,
}

impl Namespace {
    pub fn url(self) -> &'static str {
        match self {
            Namespace::None => "",
            Namespace::Html => "http://www.w3.org/1999/xhtml",
            Namespace::Svg => "http://www.w3.org/2000/svg",
            Namespace::MathMl => "http://www.w3.org/1998/Math/MathML",
            Namespace::XLink => "http://www.w3.org/1999/xlink",
            Namespace::Xml => "http://www.w3.org/XML/1998/namespace",
            Namespace::XmlNs => "http://www.w3.org/2000/xmlns/",
        }
    }
}

/// An attribute of a tag. `prefix` and `namespace` are set only for the few of SVG and MathML that have one
/// (`xlink:href`, `xml:lang`, `xmlns`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Attribute {
    pub prefix: Option<&'static str>,
    pub namespace: Namespace,
    /// The local name.
    pub name: Name,
    pub value: String,
}

impl Attribute {
    pub fn new(name: impl Into<Name>, value: impl Into<String>) -> Attribute {
        Attribute { prefix: None, namespace: Namespace::None, name: name.into(), value: value.into() }
    }
}

macro_rules! names {
    ($($constant:ident = $text:literal,)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u16)]
        enum Index { $($constant,)* }

        static KNOWN: &[&str] = &[$($text,)*];

        #[allow(dead_code)]
        impl Name {
            $(pub(crate) const $constant: Name = Name(Repr::Known(Index::$constant as u16));)*
        }
    };
}

names! {
    A = "a",
    ACTION = "action",
    ADDRESS = "address",
    ALT = "alt",
    ALT_GLYPH = "altGlyph",
    ANNOTATION_XML = "annotation-xml",
    APPLET = "applet",
    AREA = "area",
    ARTICLE = "article",
    ASIDE = "aside",
    AUDIO = "audio",
    B = "b",
    BASE = "base",
    BASEFONT = "basefont",
    BGSOUND = "bgsound",
    BIG = "big",
    BLOCKQUOTE = "blockquote",
    BODY = "body",
    BR = "br",
    BUTTON = "button",
    CANVAS = "canvas",
    CAPTION = "caption",
    CENTER = "center",
    CHARSET = "charset",
    CITE = "cite",
    CLASS = "class",
    CODE = "code",
    COL = "col",
    COLGROUP = "colgroup",
    COLOR = "color",
    CONTENT = "content",
    CUSTOMELEMENTREGISTRY = "customelementregistry",
    DATA = "data",
    DATALIST = "datalist",
    DD = "dd",
    DEFINITION_URL = "definitionURL",
    DEFINITIONURL = "definitionurl",
    DEL = "del",
    DESC = "desc",
    DETAILS = "details",
    DFN = "dfn",
    DIALOG = "dialog",
    DIR = "dir",
    DIV = "div",
    DL = "dl",
    DT = "dt",
    EM = "em",
    EMBED = "embed",
    ENCODING = "encoding",
    FACE = "face",
    FIELDSET = "fieldset",
    FIGCAPTION = "figcaption",
    FIGURE = "figure",
    FONT = "font",
    FOOTER = "footer",
    FOREIGN_OBJECT = "foreignObject",
    FORM = "form",
    FRAME = "frame",
    FRAMESET = "frameset",
    G = "g",
    H1 = "h1",
    H2 = "h2",
    H3 = "h3",
    H4 = "h4",
    H5 = "h5",
    H6 = "h6",
    HEAD = "head",
    HEADER = "header",
    HEIGHT = "height",
    HGROUP = "hgroup",
    HR = "hr",
    HREF = "href",
    HTML = "html",
    HTTP_EQUIV = "http-equiv",
    I = "i",
    ID = "id",
    IFRAME = "iframe",
    IMAGE = "image",
    IMG = "img",
    INPUT = "input",
    INS = "ins",
    IS = "is",
    KBD = "kbd",
    KEYGEN = "keygen",
    LABEL = "label",
    LANG = "lang",
    LEGEND = "legend",
    LI = "li",
    LINK = "link",
    LISTING = "listing",
    MAIN = "main",
    MALIGNMARK = "malignmark",
    MAP = "map",
    MARK = "mark",
    MARQUEE = "marquee",
    MATH = "math",
    MENU = "menu",
    MENUITEM = "menuitem",
    META = "meta",
    METER = "meter",
    MGLYPH = "mglyph",
    MI = "mi",
    MN = "mn",
    MO = "mo",
    MS = "ms",
    MTEXT = "mtext",
    NAME = "name",
    NAV = "nav",
    NOBR = "nobr",
    NOEMBED = "noembed",
    NOFRAMES = "noframes",
    NOSCRIPT = "noscript",
    OBJECT = "object",
    OL = "ol",
    OPTGROUP = "optgroup",
    OPTION = "option",
    OUTPUT = "output",
    P = "p",
    PARAM = "param",
    PATH = "path",
    PICTURE = "picture",
    PLAINTEXT = "plaintext",
    PRE = "pre",
    PROGRESS = "progress",
    PROMPT = "prompt",
    Q = "q",
    RB = "rb",
    REL = "rel",
    ROLE = "role",
    RP = "rp",
    RT = "rt",
    RTC = "rtc",
    RUBY = "ruby",
    S = "s",
    SAMP = "samp",
    SCRIPT = "script",
    SEARCH = "search",
    SECTION = "section",
    SELECT = "select",
    SELECTEDCONTENT = "selectedcontent",
    SHADOWROOTCLONABLE = "shadowrootclonable",
    SHADOWROOTCUSTOMELEMENTREGISTRY = "shadowrootcustomelementregistry",
    SHADOWROOTDELEGATESFOCUS = "shadowrootdelegatesfocus",
    SHADOWROOTMODE = "shadowrootmode",
    SHADOWROOTSERIALIZABLE = "shadowrootserializable",
    SHADOWROOTSLOTASSIGNMENT = "shadowrootslotassignment",
    SIZE = "size",
    SLOT = "slot",
    SMALL = "small",
    SOURCE = "source",
    SPACE = "space",
    SPAN = "span",
    SRC = "src",
    STRIKE = "strike",
    STRONG = "strong",
    STYLE = "style",
    SUB = "sub",
    SUMMARY = "summary",
    SUP = "sup",
    SVG = "svg",
    TABLE = "table",
    TARGET = "target",
    TBODY = "tbody",
    TD = "td",
    TEMPLATE = "template",
    TEXTAREA = "textarea",
    TFOOT = "tfoot",
    TH = "th",
    THEAD = "thead",
    TIME = "time",
    TITLE = "title",
    TR = "tr",
    TRACK = "track",
    TT = "tt",
    TYPE = "type",
    U = "u",
    UL = "ul",
    VALUE = "value",
    VAR = "var",
    VIDEO = "video",
    WBR = "wbr",
    WIDTH = "width",
    XLINK = "xlink",
    XMLNS = "xmlns",
    XMP = "xmp",
}
