//! Finding a page's encoding (HTML Standard 13.2.3.2) and decoding it as it arrives.

use super::{Decoder, Encoding};

/// How sure the parser is of the encoding (13.2.3).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Confidence {
    /// A `<meta charset>` found later may still change it.
    Tentative,
    Certain,
}

/// What is known of a page's encoding before its bytes are read.
#[derive(Clone, Copy, Debug, Default)]
pub struct EncodingHints {
    /// The transport's charset (Content-Type), or one the person chose.
    pub transport: Option<Encoding>,
    /// The encoding of the page this one is in, when the two share an origin.
    pub parent: Option<Encoding>,
    /// Used when nothing says (windows-1252 when `None`; `fallback_for_locale` gives a language's).
    pub fallback: Option<Encoding>,
}

/// The standard's "suggested default encoding" for a person's language (a BCP 47 tag): windows-874 for Thai.
pub fn fallback_for_locale(tag: &str) -> Encoding {
    let tag = tag.to_ascii_lowercase();
    let mut parts = tag.split(['-', '_']);
    let label = match parts.next().unwrap_or("") {
        "th" => "windows-874",
        "ar" | "fa" => "windows-1256",
        "az" | "ku" | "tr" => "windows-1254",
        "ba" | "be" | "bg" | "kk" | "ky" | "mk" | "ru" | "sah" | "sr" | "tg" | "tt" | "uk" => "windows-1251",
        "cs" | "hr" | "sk" => "windows-1250",
        "el" => "iso-8859-7",
        "et" | "lt" | "lv" => "windows-1257",
        "he" => "windows-1255",
        "hu" | "pl" | "sl" => "iso-8859-2",
        "ja" => "shift_jis",
        "ko" => "euc-kr",
        "vi" => "windows-1258",
        "zh" if parts.any(|p| matches!(p, "hant" | "hk" | "mo" | "tw")) => "big5",
        "zh" => "gbk",
        _ => "windows-1252",
    };
    Encoding::for_label(label).unwrap_or(Encoding::WINDOWS_1252)
}

/// The bytes looked at before parsing begins (the standard's 1024).
const PRESCAN: usize = 1024;

/// A page's bytes, in pieces of any size, to its text: the encoding sniffing algorithm, then the decoder.
#[derive(Debug)]
pub struct ByteStream {
    hints: EncodingHints,
    /// Bytes waiting until the encoding is known.
    waiting: Vec<u8>,
    decoder: Option<(Decoder, Confidence)>,
}

impl ByteStream {
    pub fn new(hints: EncodingHints) -> ByteStream {
        ByteStream { hints, waiting: Vec::new(), decoder: None }
    }

    /// The encoding and how sure it is, once enough bytes have come.
    pub fn encoding(&self) -> Option<(Encoding, Confidence)> {
        self.decoder.as_ref().map(|(d, c)| (d.encoding(), *c))
    }

    /// The text of the next bytes, put on the end of `out`. Nothing comes out until the encoding is known: 1024
    /// bytes, or the end.
    pub fn push(&mut self, bytes: &[u8], out: &mut String) {
        if let Some((decoder, _)) = &mut self.decoder {
            return decoder.decode(bytes, out);
        }
        self.waiting.extend_from_slice(bytes);
        // With an encoding from the transport only a byte order mark (3 bytes) can change it.
        let enough = if self.hints.transport.is_some() { 3 } else { PRESCAN };
        if self.waiting.len() >= enough {
            self.start(out);
        }
    }

    /// The end of the bytes.
    pub fn finish(&mut self, out: &mut String) {
        if self.decoder.is_none() {
            self.start(out);
        }
        if let Some((decoder, _)) = &mut self.decoder {
            decoder.finish(out);
        }
    }

    fn start(&mut self, out: &mut String) {
        let bytes = std::mem::take(&mut self.waiting);
        let (encoding, confidence, skip) = sniff(&bytes, &self.hints);
        let mut decoder = Decoder::new(encoding);
        decoder.decode(&bytes[skip..], out);
        self.decoder = Some((decoder, confidence));
    }
}

/// The encoding sniffing algorithm, over the bytes there are: the encoding, how sure, and the byte order mark's
/// length.
pub fn sniff(bytes: &[u8], hints: &EncodingHints) -> (Encoding, Confidence, usize) {
    if let Some((encoding, length)) = Encoding::for_bom(bytes) {
        return (encoding, Confidence::Certain, length);
    }
    if let Some(encoding) = hints.transport {
        return (encoding, Confidence::Certain, 0);
    }
    let tentative = prescan(&bytes[..bytes.len().min(PRESCAN)])
        .or(hints.parent.filter(|e| !e.is_utf16()))
        .or(hints.fallback)
        .unwrap_or(Encoding::WINDOWS_1252);
    (tentative, Confidence::Tentative, 0)
}

/// "Changing the encoding while parsing" (13.2.3.4), steps 2 and 3: what a declaration inside the page means.
pub fn declared(encoding: Encoding) -> Encoding {
    match encoding {
        e if e.is_utf16() => Encoding::UTF_8,
        Encoding::X_USER_DEFINED => Encoding::WINDOWS_1252,
        e => e,
    }
}

/// "Prescan a byte stream to determine its encoding".
pub fn prescan(bytes: &[u8]) -> Option<Encoding> {
    prescan_markup(bytes).or_else(|| xml_encoding(bytes))
}

fn space(b: u8) -> bool {
    matches!(b, b'\t' | b'\n' | 0x0C | b'\r' | b' ')
}

/// `None` when the bytes run out, anywhere.
fn prescan_markup(bytes: &[u8]) -> Option<Encoding> {
    if bytes.starts_with(b"<\0?\0x\0") {
        return Some(Encoding::UTF_16LE);
    }
    if bytes.starts_with(b"\0<\0?\0x") {
        return Some(Encoding::UTF_16BE);
    }
    let mut at = 0;
    loop {
        at += bytes.get(at..)?.iter().position(|b| *b == b'<')?;
        let rest = &bytes[at..];
        if rest.starts_with(b"<!--") {
            // The two hyphens may be the ones of `<!--`.
            at += 2 + rest[2..].windows(3).position(|w| w == b"-->")? + 2;
        } else if rest.len() > 5 && rest[..5].eq_ignore_ascii_case(b"<meta") && (space(rest[5]) || rest[5] == b'/') {
            at += 5;
            if let Some(encoding) = meta(bytes, &mut at)? {
                return Some(encoding);
            }
        } else {
            let name = if rest.get(1) == Some(&b'/') { 2 } else { 1 };
            if rest.get(name)?.is_ascii_alphabetic() {
                at += rest.iter().position(|b| space(*b) || *b == b'>')?;
                while attribute(bytes, &mut at)?.is_some() {}
            } else if matches!(rest[1], b'!' | b'/' | b'?') {
                at += rest.iter().position(|b| *b == b'>')?;
            }
        }
        at += 1;
    }
}

/// The attributes of a `<meta` in the prescan: its encoding if it declares one, the outer `None` at the end of the
/// bytes.
fn meta(bytes: &[u8], at: &mut usize) -> Option<Option<Encoding>> {
    // Only the first attribute of each of the three names counts.
    let (mut seen_http, mut seen_content, mut seen_charset) = (false, false, false);
    let mut got_pragma = false;
    let mut need_pragma = None;
    // The outer `None` is "null", the inner one "failure".
    let mut charset: Option<Option<Encoding>> = None;
    while let Some((name, value)) = attribute(bytes, at)? {
        match name.as_slice() {
            b"http-equiv" if !std::mem::replace(&mut seen_http, true) => got_pragma = value == b"content-type",
            b"content" if !std::mem::replace(&mut seen_content, true) => {
                if charset.is_none() {
                    if let Some(encoding) = encoding_in_content(&latin1(&value)) {
                        charset = Some(Some(encoding));
                        need_pragma = Some(true);
                    }
                }
            }
            b"charset" if !std::mem::replace(&mut seen_charset, true) => {
                charset = Some(Encoding::for_label(&latin1(&value)));
                need_pragma = Some(false);
            }
            _ => {}
        }
    }
    let found = match need_pragma {
        None => None,
        Some(true) if !got_pragma => None,
        Some(_) => charset.flatten(),
    };
    Some(found.map(declared))
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}

type Attribute = (Vec<u8>, Vec<u8>);

/// "Get an attribute": the outer `None` at the end of the bytes, the inner one when the tag has no more.
fn attribute(bytes: &[u8], at: &mut usize) -> Option<Option<Attribute>> {
    while space(*bytes.get(*at)?) || bytes[*at] == b'/' {
        *at += 1;
    }
    if bytes[*at] == b'>' {
        return Some(None);
    }
    let (mut name, mut value) = (Vec::new(), Vec::new());
    loop {
        match *bytes.get(*at)? {
            b'=' if !name.is_empty() => break,
            b if space(b) => {
                while space(*bytes.get(*at)?) {
                    *at += 1;
                }
                if bytes[*at] != b'=' {
                    return Some(Some((name, value)));
                }
                break;
            }
            b'/' | b'>' => return Some(Some((name, value))),
            b => name.push(b.to_ascii_lowercase()),
        }
        *at += 1;
    }
    *at += 1;
    while space(*bytes.get(*at)?) {
        *at += 1;
    }
    match bytes[*at] {
        quote @ (b'"' | b'\'') => {
            *at += 1;
            let length = bytes[*at..].iter().position(|b| *b == quote)?;
            value = bytes[*at..*at + length].to_ascii_lowercase();
            *at += length + 1;
            // "Advance position to the next byte": a page that ends at the quote has run out.
            bytes.get(*at)?;
        }
        b'>' => {}
        _ => {
            let length = bytes[*at..].iter().position(|b| space(*b) || *b == b'>')?;
            value = bytes[*at..*at + length].to_ascii_lowercase();
            *at += length;
        }
    }
    Some(Some((name, value)))
}

/// "Extracting a character encoding from a meta element", given its content attribute's value.
pub fn encoding_in_content(content: &str) -> Option<Encoding> {
    let bytes = content.as_bytes();
    let mut at = 0;
    loop {
        at += bytes[at..].windows(7).position(|w| w.eq_ignore_ascii_case(b"charset"))? + 7;
        while at < bytes.len() && space(bytes[at]) {
            at += 1;
        }
        if bytes.get(at) == Some(&b'=') {
            break;
        }
    }
    at += 1;
    while at < bytes.len() && space(bytes[at]) {
        at += 1;
    }
    // Every byte looked for is ASCII: the cuts are at characters' edges.
    let label = match bytes.get(at)? {
        quote @ (b'"' | b'\'') => {
            let end = bytes[at + 1..].iter().position(|b| b == quote)?;
            &content[at + 1..at + 1 + end]
        }
        _ => {
            let end = bytes[at..].iter().position(|b| space(*b) || *b == b';').unwrap_or(bytes.len() - at);
            &content[at..at + end]
        }
    };
    Encoding::for_label(label)
}

/// "Get an XML encoding": `<?xml ... encoding="...">`, met in old pages.
pub fn xml_encoding(bytes: &[u8]) -> Option<Encoding> {
    if !bytes.starts_with(b"<?xml") {
        return None;
    }
    let declaration = &bytes[..bytes.iter().position(|b| *b == b'>')?];
    let mut at = declaration.windows(8).position(|w| w == b"encoding")? + 8;
    while *bytes.get(at)? <= 0x20 {
        at += 1;
    }
    if bytes[at] != b'=' {
        return None;
    }
    at += 1;
    while *bytes.get(at)? <= 0x20 {
        at += 1;
    }
    let quote = bytes[at];
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    at += 1;
    let length = bytes[at..].iter().position(|b| *b == quote)?;
    let label = &bytes[at..at + length];
    if label.iter().any(|b| *b <= 0x20) {
        return None;
    }
    Encoding::for_label(&latin1(label)).map(|e| if e.is_utf16() { Encoding::UTF_8 } else { e })
}
