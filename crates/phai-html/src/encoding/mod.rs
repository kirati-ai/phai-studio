//! Character encodings, from the Encoding Standard (encoding.spec.whatwg.org): labels, and decoders that take
//! the bytes in pieces of any size. Every encoding of the standard is here, windows-874 (TIS-620) among them.
//!
//! The tables are the standard's own indexes (`tools/gen_tables.py`).

mod labels;
pub mod sniff;

use labels::{LABELS, LAST_SINGLE_BYTE, NAMES};

/// One of the Encoding Standard's encodings.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Encoding(u8);

impl std::fmt::Debug for Encoding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl Encoding {
    pub const UTF_8: Encoding = Encoding(0);
    pub const WINDOWS_874: Encoding = Encoding(18);
    pub const WINDOWS_1252: Encoding = Encoding(21);
    pub const GBK: Encoding = Encoding(29);
    pub const GB18030: Encoding = Encoding(30);
    pub const BIG5: Encoding = Encoding(31);
    pub const EUC_JP: Encoding = Encoding(32);
    pub const ISO_2022_JP: Encoding = Encoding(33);
    pub const SHIFT_JIS: Encoding = Encoding(34);
    pub const EUC_KR: Encoding = Encoding(35);
    pub const REPLACEMENT: Encoding = Encoding(36);
    pub const UTF_16BE: Encoding = Encoding(37);
    pub const UTF_16LE: Encoding = Encoding(38);
    pub const X_USER_DEFINED: Encoding = Encoding(39);

    /// The encoding's name, as `document.characterSet` gives it.
    pub fn name(self) -> &'static str {
        NAMES[self.0 as usize]
    }

    /// "Get an encoding" (4.2): the encoding a label names, its ASCII whitespace and case not counted.
    pub fn for_label(label: &str) -> Option<Encoding> {
        let label = label.trim_matches(|c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' '));
        // The longest label is 19 bytes: a long attribute value is not worth a copy.
        if label.len() > 32 {
            return None;
        }
        let label = label.to_ascii_lowercase();
        LABELS.binary_search_by(|(l, _)| (*l).cmp(&label)).ok().map(|i| Encoding(LABELS[i].1))
    }

    /// Every encoding there is, UTF-8 first.
    pub fn all() -> impl Iterator<Item = Encoding> {
        (0..NAMES.len() as u8).map(Encoding)
    }

    pub fn is_utf16(self) -> bool {
        self == Self::UTF_16BE || self == Self::UTF_16LE
    }

    /// "BOM sniffing" (6): the encoding a byte order mark names, and how long the mark is.
    pub fn for_bom(bytes: &[u8]) -> Option<(Encoding, usize)> {
        match bytes {
            [0xEF, 0xBB, 0xBF, ..] => Some((Self::UTF_8, 3)),
            [0xFE, 0xFF, ..] => Some((Self::UTF_16BE, 2)),
            [0xFF, 0xFE, ..] => Some((Self::UTF_16LE, 2)),
            _ => None,
        }
    }

    /// Decodes a whole text, a byte order mark first deciding (and then left out), as the standard's "decode".
    pub fn decode(self, bytes: &[u8]) -> String {
        let (encoding, skip) = Self::for_bom(bytes).unwrap_or((self, 0));
        let mut out = String::with_capacity(bytes.len());
        let mut decoder = Decoder::new(encoding);
        decoder.decode(&bytes[skip..], &mut out);
        decoder.finish(&mut out);
        out
    }
}

static SINGLE_BYTE: &[u8] = include_bytes!("single-byte.bin");
static GB18030: &[u8] = include_bytes!("gb18030.bin");
static GB18030_RANGES: &[u8] = include_bytes!("gb18030-ranges.bin");
static BIG5: &[u8] = include_bytes!("big5.bin");
static JIS0208: &[u8] = include_bytes!("jis0208.bin");
static JIS0212: &[u8] = include_bytes!("jis0212.bin");
static EUC_KR: &[u8] = include_bytes!("euc-kr.bin");

/// "Index code point" in a table of 16-bit entries (0 is null).
fn index16(table: &[u8], pointer: u32) -> Option<char> {
    let at = pointer as usize * 2;
    let pair = table.get(at..at + 2)?;
    char::from_u32(u16::from_le_bytes([pair[0], pair[1]]) as u32).filter(|c| *c != '\0')
}

fn big5_index(pointer: u32) -> Option<char> {
    let at = pointer as usize * 3;
    let e = BIG5.get(at..at + 3)?;
    char::from_u32(u32::from_le_bytes([e[0], e[1], e[2], 0])).filter(|c| *c != '\0')
}

/// "Index gb18030 ranges code point" (5).
fn gb18030_range(pointer: u32) -> Option<char> {
    if (pointer > 39419 && pointer < 189_000) || pointer > 1_237_575 {
        return None;
    }
    if pointer == 7457 {
        return Some('\u{E7C7}');
    }
    let entry = |i: usize| {
        let e = &GB18030_RANGES[i * 8..i * 8 + 8];
        (u32::from_le_bytes([e[0], e[1], e[2], e[3]]), u32::from_le_bytes([e[4], e[5], e[6], e[7]]))
    };
    let (mut low, mut high) = (0, GB18030_RANGES.len() / 8);
    while high - low > 1 {
        let middle = (low + high) / 2;
        if entry(middle).0 <= pointer {
            low = middle;
        } else {
            high = middle;
        }
    }
    let (offset, code_point) = entry(low);
    char::from_u32(code_point + pointer - offset)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Iso2022 {
    Ascii,
    Roman,
    Katakana,
    Leading,
    Trailing,
    EscapeStart,
    Escape,
}

/// What a decoder's handler gives for one byte.
enum Step {
    Continue,
    Char(char),
    /// Two code points (Big5 only).
    Two(char, char),
    Error,
    Finished,
}

/// The bytes a handler "restores to ioQueue": they are read again, before what follows.
#[derive(Default)]
struct Restored {
    bytes: [u8; 4],
    len: usize,
}

impl Restored {
    /// Restores `bytes`, to be read in this order.
    fn put(&mut self, bytes: &[u8]) {
        for b in bytes.iter().rev() {
            self.bytes[self.len] = *b;
            self.len += 1;
        }
    }

    fn take(&mut self) -> Option<u8> {
        self.len = self.len.checked_sub(1)?;
        Some(self.bytes[self.len])
    }
}

/// A decoder for one stream. The bytes may be cut anywhere, inside a character too: the text is the same.
/// What cannot be decoded becomes U+FFFD, as the standard's "replacement" error mode says. A byte order mark is
/// not looked for here (`Encoding::for_bom`, `sniff::ByteStream`).
#[derive(Clone, Debug)]
pub struct Decoder {
    encoding: Encoding,
    /// Bytes of a character begun: `gb18030 first`, `second`, `third`; `leading` of the others; UTF-8's up to 3.
    held: [u8; 3],
    held_len: u8,
    /// EUC-JP jis0212.
    jis0212: bool,
    /// UTF-16 leading surrogate.
    surrogate: u16,
    iso_state: Iso2022,
    iso_output_state: Iso2022,
    iso_output: bool,
    replacement_returned: bool,
}

impl Decoder {
    pub fn new(encoding: Encoding) -> Decoder {
        Decoder {
            encoding,
            held: [0; 3],
            held_len: 0,
            jis0212: false,
            surrogate: 0,
            iso_state: Iso2022::Ascii,
            iso_output_state: Iso2022::Ascii,
            iso_output: false,
            replacement_returned: false,
        }
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Decodes the next bytes onto the end of `out`.
    pub fn decode(&mut self, bytes: &[u8], out: &mut String) {
        match self.encoding {
            Encoding::UTF_8 => self.utf8(bytes, out),
            e if e.0 <= LAST_SINGLE_BYTE || e == Encoding::X_USER_DEFINED => single_byte(e, bytes, out),
            _ => self.multi_byte(bytes, out),
        }
    }

    /// The end of the stream: a character left unfinished becomes U+FFFD.
    pub fn finish(&mut self, out: &mut String) {
        if self.encoding == Encoding::UTF_8 {
            if std::mem::take(&mut self.held_len) > 0 {
                out.push('\u{FFFD}');
            }
            return;
        }
        loop {
            let mut restored = Restored::default();
            let finished = self.emit(None, &mut restored, out);
            while let Some(b) = restored.take() {
                self.emit(Some(b), &mut restored, out);
            }
            if finished {
                return;
            }
        }
    }

    fn utf8(&mut self, mut bytes: &[u8], out: &mut String) {
        // A character cut by the end of the last piece: bytes are added one by one until it is whole or wrong.
        while self.held_len > 0 && !bytes.is_empty() {
            let mut whole = [0; 4];
            let held = self.held_len as usize;
            whole[..held].copy_from_slice(&self.held[..held]);
            whole[held] = bytes[0];
            match std::str::from_utf8(&whole[..held + 1]) {
                Ok(text) => {
                    out.push_str(text);
                    self.held_len = 0;
                    bytes = &bytes[1..];
                }
                Err(e) if e.error_len().is_none() => {
                    self.held[held] = bytes[0];
                    self.held_len += 1;
                    bytes = &bytes[1..];
                }
                // The held bytes are one U+FFFD; this byte begins something else.
                Err(_) => {
                    out.push('\u{FFFD}');
                    self.held_len = 0;
                }
            }
        }
        while !bytes.is_empty() {
            match std::str::from_utf8(bytes) {
                Ok(text) => {
                    out.push_str(text);
                    return;
                }
                Err(e) => {
                    let good = e.valid_up_to();
                    // What from_utf8 has just found to be UTF-8.
                    out.push_str(std::str::from_utf8(&bytes[..good]).unwrap_or_default());
                    match e.error_len() {
                        Some(bad) => {
                            out.push('\u{FFFD}');
                            bytes = &bytes[good + bad..];
                        }
                        None => {
                            let rest = &bytes[good..];
                            self.held[..rest.len()].copy_from_slice(rest);
                            self.held_len = rest.len() as u8;
                            return;
                        }
                    }
                }
            }
        }
    }

    fn multi_byte(&mut self, bytes: &[u8], out: &mut String) {
        let ascii_runs = self.encoding.0 < Encoding::REPLACEMENT.0 && self.encoding != Encoding::ISO_2022_JP;
        let mut restored = Restored::default();
        let mut at = 0;
        while at < bytes.len() {
            if ascii_runs && self.held_len == 0 {
                let run = bytes[at..].iter().position(|b| !b.is_ascii()).unwrap_or(bytes.len() - at);
                out.push_str(std::str::from_utf8(&bytes[at..at + run]).unwrap_or_default());
                at += run;
                if at == bytes.len() {
                    return;
                }
            }
            self.emit(Some(bytes[at]), &mut restored, out);
            at += 1;
            while let Some(b) = restored.take() {
                self.emit(Some(b), &mut restored, out);
            }
        }
    }

    /// Runs the handler once. True when it is finished.
    fn emit(&mut self, byte: Option<u8>, restored: &mut Restored, out: &mut String) -> bool {
        let step = match self.encoding {
            Encoding::GBK | Encoding::GB18030 => self.gb18030(byte, restored),
            Encoding::ISO_2022_JP => self.iso_2022_jp(byte, restored),
            Encoding::UTF_16BE | Encoding::UTF_16LE => self.utf16(byte, restored),
            Encoding::REPLACEMENT => match byte {
                Some(_) if !self.replacement_returned => {
                    self.replacement_returned = true;
                    Step::Error
                }
                _ => Step::Finished,
            },
            Encoding::BIG5 | Encoding::EUC_JP | Encoding::SHIFT_JIS | Encoding::EUC_KR => self.two_byte(byte, restored),
            _ => Step::Finished,
        };
        match step {
            Step::Continue => {}
            Step::Char(c) => out.push(c),
            Step::Two(a, b) => {
                out.push(a);
                out.push(b);
            }
            Step::Error => out.push('\u{FFFD}'),
            Step::Finished => return true,
        }
        false
    }

    /// 10.2.1 gb18030 decoder (GBK's is the same).
    fn gb18030(&mut self, byte: Option<u8>, restored: &mut Restored) -> Step {
        let held = std::mem::take(&mut self.held_len);
        let [first, second, third] = self.held;
        let Some(byte) = byte else {
            return if held == 0 { Step::Finished } else { Step::Error };
        };
        let hold = |this: &mut Self| {
            this.held[held as usize] = byte;
            this.held_len = held + 1;
            Step::Continue
        };
        match held {
            3 => {
                if !byte.is_ascii_digit() {
                    restored.put(&[second, third, byte]);
                    return Step::Error;
                }
                let pointer = (first as u32 - 0x81) * 12600
                    + (second as u32 - 0x30) * 1260
                    + (third as u32 - 0x81) * 10
                    + (byte as u32 - 0x30);
                gb18030_range(pointer).map_or(Step::Error, Step::Char)
            }
            2 => {
                if (0x81..=0xFE).contains(&byte) {
                    return hold(self);
                }
                restored.put(&[second, byte]);
                Step::Error
            }
            1 => {
                if byte.is_ascii_digit() {
                    return hold(self);
                }
                let offset = if byte < 0x7F { 0x40 } else { 0x41 };
                let found = match byte {
                    0x40..=0x7E | 0x80..=0xFE => index16(GB18030, (first as u32 - 0x81) * 190 + byte as u32 - offset),
                    _ => None,
                };
                found_or_error(found, byte, restored)
            }
            _ => match byte {
                0..=0x7F => Step::Char(byte as char),
                0x80 => Step::Char('€'),
                0x81..=0xFE => hold(self),
                _ => Step::Error,
            },
        }
    }

    /// Big5 (11.1.1), EUC-JP (12.1.1), Shift_JIS (12.3.1) and EUC-KR (13.1.1): a leading byte, then a trailing one.
    fn two_byte(&mut self, byte: Option<u8>, restored: &mut Restored) -> Step {
        let held = std::mem::take(&mut self.held_len);
        let Some(byte) = byte else {
            self.jis0212 = false;
            return if held == 0 { Step::Finished } else { Step::Error };
        };
        let wide = byte as u32;
        if held == 0 {
            let begins = match self.encoding {
                Encoding::EUC_JP => matches!(byte, 0x8E | 0x8F | 0xA1..=0xFE),
                Encoding::SHIFT_JIS => match byte {
                    0x80 => return Step::Char('\u{80}'),
                    0xA1..=0xDF => return char::from_u32(0xFF61 - 0xA1 + wide).map_or(Step::Error, Step::Char),
                    _ => matches!(byte, 0x81..=0x9F | 0xE0..=0xFC),
                },
                _ => matches!(byte, 0x81..=0xFE),
            };
            return if byte.is_ascii() {
                Step::Char(byte as char)
            } else if begins {
                self.held[0] = byte;
                self.held_len = 1;
                Step::Continue
            } else {
                Step::Error
            };
        }
        let lead = self.held[0] as u32;
        let found = match self.encoding {
            Encoding::BIG5 => {
                let offset = if byte < 0x7F { 0x40 } else { 0x62 };
                match byte {
                    0x40..=0x7E | 0xA1..=0xFE => match (lead - 0x81) * 157 + wide - offset {
                        1133 => return Step::Two('\u{CA}', '\u{304}'),
                        1135 => return Step::Two('\u{CA}', '\u{30C}'),
                        1164 => return Step::Two('\u{EA}', '\u{304}'),
                        1166 => return Step::Two('\u{EA}', '\u{30C}'),
                        pointer => big5_index(pointer),
                    },
                    _ => None,
                }
            }
            Encoding::EUC_JP => {
                if lead == 0x8E && (0xA1..=0xDF).contains(&byte) {
                    return char::from_u32(0xFF61 - 0xA1 + wide).map_or(Step::Error, Step::Char);
                }
                if lead == 0x8F && (0xA1..=0xFE).contains(&byte) {
                    self.jis0212 = true;
                    self.held[0] = byte;
                    self.held_len = 1;
                    return Step::Continue;
                }
                let table = if std::mem::take(&mut self.jis0212) { JIS0212 } else { JIS0208 };
                if lead >= 0xA1 && (0xA1..=0xFE).contains(&byte) {
                    index16(table, (lead - 0xA1) * 94 + wide - 0xA1)
                } else {
                    None
                }
            }
            Encoding::SHIFT_JIS => {
                let offset = if byte < 0x7F { 0x40 } else { 0x41 };
                let lead_offset = if lead < 0xA0 { 0x81 } else { 0xC1 };
                match byte {
                    0x40..=0x7E | 0x80..=0xFC => match (lead - lead_offset) * 188 + wide - offset {
                        // Windows' EUDC: the private use area.
                        pointer @ 8836..=10715 => char::from_u32(0xE000 - 8836 + pointer),
                        pointer => index16(JIS0208, pointer),
                    },
                    _ => None,
                }
            }
            _ => match byte {
                0x41..=0xFE => index16(EUC_KR, (lead - 0x81) * 190 + wide - 0x41),
                _ => None,
            },
        };
        found_or_error(found, byte, restored)
    }

    /// 12.2.1 ISO-2022-JP decoder.
    fn iso_2022_jp(&mut self, byte: Option<u8>, restored: &mut Restored) -> Step {
        use Iso2022::*;
        let state = self.iso_state;
        match state {
            Ascii | Roman | Katakana | Leading => {
                let Some(byte) = byte else { return Step::Finished };
                if byte == 0x1B {
                    self.iso_state = EscapeStart;
                    return Step::Continue;
                }
                self.iso_output = false;
                match (state, byte) {
                    (Roman, 0x5C) => Step::Char('¥'),
                    (Roman, 0x7E) => Step::Char('\u{203E}'),
                    (Ascii | Roman, 0..=0x7F) if byte != 0x0E && byte != 0x0F => Step::Char(byte as char),
                    (Katakana, 0x21..=0x5F) => {
                        char::from_u32(0xFF61 - 0x21 + byte as u32).map_or(Step::Error, Step::Char)
                    }
                    (Leading, 0x21..=0x7E) => {
                        self.held[0] = byte;
                        self.iso_state = Trailing;
                        Step::Continue
                    }
                    _ => Step::Error,
                }
            }
            Trailing => {
                self.iso_state = Leading;
                match byte {
                    Some(0x1B) => {
                        self.iso_state = EscapeStart;
                        Step::Error
                    }
                    Some(byte @ 0x21..=0x7E) => {
                        let pointer = (self.held[0] as u32 - 0x21) * 94 + byte as u32 - 0x21;
                        index16(JIS0208, pointer).map_or(Step::Error, Step::Char)
                    }
                    _ => Step::Error,
                }
            }
            EscapeStart => {
                if let Some(byte @ (0x24 | 0x28)) = byte {
                    self.held[0] = byte;
                    self.iso_state = Escape;
                    return Step::Continue;
                }
                if let Some(byte) = byte {
                    restored.put(&[byte]);
                }
                self.iso_output = false;
                self.iso_state = self.iso_output_state;
                Step::Error
            }
            Escape => {
                let lead = self.held[0];
                let state = match (lead, byte) {
                    (0x28, Some(0x42)) => Some(Ascii),
                    (0x28, Some(0x4A)) => Some(Roman),
                    (0x28, Some(0x49)) => Some(Katakana),
                    (0x24, Some(0x40 | 0x42)) => Some(Leading),
                    _ => None,
                };
                if let Some(state) = state {
                    self.iso_state = state;
                    self.iso_output_state = state;
                    return if std::mem::replace(&mut self.iso_output, true) { Step::Error } else { Step::Continue };
                }
                match byte {
                    Some(byte) => restored.put(&[lead, byte]),
                    None => restored.put(&[lead]),
                }
                self.iso_output = false;
                self.iso_state = self.iso_output_state;
                Step::Error
            }
        }
    }

    /// 14.2.1 shared UTF-16 decoder.
    fn utf16(&mut self, byte: Option<u8>, restored: &mut Restored) -> Step {
        let Some(byte) = byte else {
            let unfinished = std::mem::take(&mut self.held_len) > 0 || self.surrogate != 0;
            self.surrogate = 0;
            return if unfinished { Step::Error } else { Step::Finished };
        };
        if self.held_len == 0 {
            self.held[0] = byte;
            self.held_len = 1;
            return Step::Continue;
        }
        self.held_len = 0;
        let pair = [self.held[0], byte];
        let unit = if self.encoding == Encoding::UTF_16BE { u16::from_be_bytes(pair) } else { u16::from_le_bytes(pair) };
        let leading = std::mem::take(&mut self.surrogate);
        if leading != 0 {
            if (0xDC00..=0xDFFF).contains(&unit) {
                let c = 0x10000 + ((leading as u32 - 0xD800) << 10) + (unit as u32 - 0xDC00);
                return char::from_u32(c).map_or(Step::Error, Step::Char);
            }
            restored.put(&pair);
            return Step::Error;
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            self.surrogate = unit;
            return Step::Continue;
        }
        // A trailing surrogate alone is no char: an error.
        char::from_u32(unit as u32).map_or(Step::Error, Step::Char)
    }
}

/// The end of every two-byte handler: the character, or an error with an ASCII byte read again.
fn found_or_error(found: Option<char>, byte: u8, restored: &mut Restored) -> Step {
    if let Some(c) = found {
        return Step::Char(c);
    }
    if byte.is_ascii() {
        restored.put(&[byte]);
    }
    Step::Error
}

/// 9.1 single-byte decoder, and x-user-defined's (14.5.1).
fn single_byte(encoding: Encoding, mut bytes: &[u8], out: &mut String) {
    let table = (encoding != Encoding::X_USER_DEFINED).then(|| &SINGLE_BYTE[(encoding.0 as usize - 1) * 256..][..256]);
    while !bytes.is_empty() {
        let run = bytes.iter().position(|b| !b.is_ascii()).unwrap_or(bytes.len());
        out.push_str(std::str::from_utf8(&bytes[..run]).unwrap_or_default());
        bytes = &bytes[run..];
        let run = bytes.iter().position(|b| b.is_ascii()).unwrap_or(bytes.len());
        for b in &bytes[..run] {
            let high = *b as u32 - 0x80;
            let c = match table {
                Some(table) => index16(table, high),
                None => char::from_u32(0xF780 + high),
            };
            out.push(c.unwrap_or('\u{FFFD}'));
        }
        bytes = &bytes[run..];
    }
}
