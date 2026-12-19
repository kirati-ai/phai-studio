//! The decoders and the encoding sniffing.

use phai_html::encoding::sniff::{fallback_for_locale, sniff, ByteStream, Confidence, EncodingHints};
use phai_html::encoding::{Decoder, Encoding};

/// Decodes whole, then in pieces of 1, 2, 3 and 7 bytes: every way must give the same text.
fn decode(encoding: Encoding, bytes: &[u8]) -> String {
    let mut whole = String::new();
    let mut decoder = Decoder::new(encoding);
    decoder.decode(bytes, &mut whole);
    decoder.finish(&mut whole);
    for size in [1, 2, 3, 7] {
        let mut cut = String::new();
        let mut decoder = Decoder::new(encoding);
        for piece in bytes.chunks(size) {
            decoder.decode(piece, &mut cut);
        }
        decoder.finish(&mut cut);
        assert_eq!(cut, whole, "{encoding:?} in pieces of {size}: {bytes:02x?}");
    }
    whole
}

fn label(l: &str) -> Encoding {
    Encoding::for_label(l).unwrap_or_else(|| panic!("no encoding {l}"))
}

#[test]
fn constants_and_labels() {
    for (e, name) in [
        (Encoding::UTF_8, "UTF-8"),
        (Encoding::WINDOWS_874, "windows-874"),
        (Encoding::WINDOWS_1252, "windows-1252"),
        (Encoding::GBK, "GBK"),
        (Encoding::GB18030, "gb18030"),
        (Encoding::BIG5, "Big5"),
        (Encoding::EUC_JP, "EUC-JP"),
        (Encoding::ISO_2022_JP, "ISO-2022-JP"),
        (Encoding::SHIFT_JIS, "Shift_JIS"),
        (Encoding::EUC_KR, "EUC-KR"),
        (Encoding::REPLACEMENT, "replacement"),
        (Encoding::UTF_16BE, "UTF-16BE"),
        (Encoding::UTF_16LE, "UTF-16LE"),
        (Encoding::X_USER_DEFINED, "x-user-defined"),
    ] {
        assert_eq!(e.name(), name);
        if e != Encoding::REPLACEMENT {
            assert_eq!(label(name), e);
        }
    }
    for l in ["TIS-620", " windows-874\n", "dos-874", "iso-8859-11", "iso8859-11"] {
        assert_eq!(label(l), Encoding::WINDOWS_874);
    }
    assert_eq!(label("latin1"), Encoding::WINDOWS_1252);
    assert_eq!(Encoding::for_label("utf-7"), None);
    assert_eq!(Encoding::for_label(&"x".repeat(1 << 20)), None);
}

#[test]
fn thai() {
    let bytes = b"\xCA\xC7\xD1\xCA\xB4\xD5 \xE4\xBC\xE8 <b>\x80\x85\xDB";
    assert_eq!(decode(Encoding::WINDOWS_874, bytes), "สวัสดี ไผ่ <b>€…\u{FFFD}");
    let text = "สวัสดีชาวโลก ไผ่";
    assert_eq!(decode(Encoding::UTF_8, text.as_bytes()), text);
    let little: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    assert_eq!(decode(Encoding::UTF_16LE, &little), text);
    let big: Vec<u8> = text.encode_utf16().flat_map(|u| u.to_be_bytes()).collect();
    assert_eq!(decode(Encoding::UTF_16BE, &big), text);
}

#[test]
fn utf8_errors() {
    // One U+FFFD for each "maximal subpart" (Encoding Standard 8.1.1).
    for (bytes, text) in [
        (&b"a\xE0\xB8"[..], "a\u{FFFD}"),
        (b"\xE0\xB8a", "\u{FFFD}a"),
        (b"\xC0\x80", "\u{FFFD}\u{FFFD}"),
        (b"\xED\xA0\x80", "\u{FFFD}\u{FFFD}\u{FFFD}"),
        (b"\xF0\x9F\x8E\xF0\x9F\x8E\x8B", "\u{FFFD}🎋"),
        (b"\xF4\x90\x80\x80", "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"),
        (b"\xE0\xE0\xB8\x81", "\u{FFFD}ก"),
    ] {
        assert_eq!(decode(Encoding::UTF_8, bytes), text, "{bytes:02x?}");
        assert_eq!(String::from_utf8_lossy(bytes), text);
    }
}

#[test]
fn utf16_surrogates() {
    assert_eq!(decode(Encoding::UTF_16LE, b"\x3C\xD8\x8B\xDF"), "🎋");
    assert_eq!(decode(Encoding::UTF_16LE, b"\x3C\xD8a\0"), "\u{FFFD}a");
    assert_eq!(decode(Encoding::UTF_16LE, b"\x00\xDCa\0"), "\u{FFFD}a");
    assert_eq!(decode(Encoding::UTF_16LE, b"\x3C\xD8\x3C\xD8\x8B\xDF"), "\u{FFFD}🎋");
    assert_eq!(decode(Encoding::UTF_16LE, b"a\0\x3C\xD8"), "a\u{FFFD}");
    assert_eq!(decode(Encoding::UTF_16LE, b"a\0b"), "a\u{FFFD}");
}

#[test]
fn east_asian() {
    assert_eq!(decode(Encoding::GBK, b"\xD6\xD0\xCE\xC4\x80"), "中文€");
    assert_eq!(decode(Encoding::GB18030, b"\x81\x30\x81\x30"), "\u{80}");
    assert_eq!(decode(Encoding::GB18030, b"\x90\x30\x81\x30"), "\u{10000}");
    assert_eq!(decode(Encoding::GB18030, b"\xE3\x32\x9A\x35"), "\u{10FFFF}");
    assert_eq!(decode(Encoding::GB18030, b"\xE3\x32\x9A\x36"), "\u{FFFD}");
    // The bytes after a wrong first one are read again.
    assert_eq!(decode(Encoding::GB18030, b"\x81\x30\x81<"), "\u{FFFD}0\u{FFFD}<");
    assert_eq!(decode(Encoding::BIG5, b"\xA4\xA4\xA4\xE5"), "中文");
    assert_eq!(decode(Encoding::BIG5, b"\x88\x62"), "\u{CA}\u{304}");
    assert_eq!(decode(Encoding::BIG5, b"\x87\x40"), "\u{43F0}");
    assert_eq!(decode(Encoding::SHIFT_JIS, b"\x93\xFA\x96\x7B\xB1\xF0\x40"), "日本ｱ\u{E000}");
    assert_eq!(decode(Encoding::EUC_JP, b"\xC6\xFC\xCB\xDC\x8E\xB1\x8F\xB0\xA1"), "日本ｱ丂");
    assert_eq!(decode(Encoding::EUC_KR, b"\xC7\xD1\xB1\xDB"), "한글");
    // A leading byte never swallows ASCII: `<` after it is still `<`.
    for e in [Encoding::BIG5, Encoding::EUC_JP, Encoding::SHIFT_JIS, Encoding::EUC_KR, Encoding::GBK] {
        assert_eq!(decode(e, b"\x81<b>"), "\u{FFFD}<b>", "{e:?}");
        assert_eq!(decode(e, b"a\x81"), "a\u{FFFD}", "{e:?}");
    }
}

/// tests/data/iso-2022-jp.txt: the cases of web-platform-tests' encoding/iso-2022-jp-decoder.any.js.
#[test]
fn iso_2022_jp() {
    let mut n = 0;
    for line in include_str!("data/iso-2022-jp.txt").lines().filter(|l| !l.starts_with('#')) {
        let (bytes, text) = line.split_once('\t').unwrap();
        let bytes: Vec<u8> = bytes.split(' ').map(|b| u8::from_str_radix(b, 16).unwrap()).collect();
        let text: String =
            text.split(' ').map(|c| char::from_u32(u32::from_str_radix(c, 16).unwrap()).unwrap()).collect();
        assert_eq!(decode(Encoding::ISO_2022_JP, &bytes), text, "{line}");
        n += 1;
    }
    assert_eq!(n, 34);
}

#[test]
fn replacement_and_user_defined() {
    assert_eq!(decode(Encoding::REPLACEMENT, b"<script>"), "\u{FFFD}");
    assert_eq!(decode(Encoding::REPLACEMENT, b""), "");
    assert_eq!(decode(Encoding::X_USER_DEFINED, b"a\x80\xFF"), "a\u{F780}\u{F7FF}");
}

/// Every encoding, over bytes of every kind: no panic, and the same text however they are cut.
#[test]
fn any_bytes_any_cut() {
    let rounds = std::env::var("PHAI_FUZZ_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(40u64);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..rounds {
        let bytes: Vec<u8> = (0..random() % 64)
            .map(|_| match random() % 4 {
                0 => b"0159@~<>$(BJI\x1B"[(random() % 14) as usize],
                _ => random() as u8,
            })
            .collect();
        for e in Encoding::all() {
            decode(e, &bytes);
        }
    }
}

/// html5lib-tests encoding/*.dat: the encoding the page's bytes give.
#[test]
fn html5lib() {
    let (mut passed, mut failed) = (0, Vec::new());
    for (name, file) in [
        ("tests1.dat", &include_bytes!("data/html5lib/encoding/tests1.dat")[..]),
        ("tests2.dat", include_bytes!("data/html5lib/encoding/tests2.dat")),
        ("test-yahoo-jp.dat", include_bytes!("data/html5lib/encoding/test-yahoo-jp.dat")),
    ] {
        let mut rest = file;
        while let Some(at) = find(rest, b"#data\n") {
            rest = &rest[at + 6..];
            let end = find(rest, b"\n#encoding\n").unwrap();
            let data = &rest[..end];
            rest = &rest[end + 11..];
            let line = &rest[..rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len())];
            let want = label(std::str::from_utf8(line).unwrap());
            // These tests are of the whole page (a declaration after the first 1024 bytes too), as the parser
            // finds it.
            let hints = EncodingHints::default();
            let got = phai_html::Document::parse_bytes_with(data, hints, Default::default()).encoding.unwrap();
            if got == want {
                passed += 1;
            } else {
                failed.push(format!("{name}: want {want:?}, got {got:?}: {}", String::from_utf8_lossy(data)));
            }
        }
    }
    assert!(failed.is_empty(), "{passed} passed, {} failed:\n{}", failed.len(), failed.join("\n---\n"));
    assert_eq!(passed, 82);
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).position(|w| w == what)
}

#[test]
fn sniffing() {
    let none = EncodingHints::default();
    let thai = EncodingHints { fallback: Some(fallback_for_locale("th-TH")), ..none };
    let sniffed = |bytes: &[u8], hints: &EncodingHints| {
        let (e, c, _) = sniff(bytes, hints);
        (e.name(), c)
    };
    use Confidence::*;
    assert_eq!(sniffed(b"<p>", &none), ("windows-1252", Tentative));
    assert_eq!(sniffed(b"<p>", &thai), ("windows-874", Tentative));
    assert_eq!(sniffed(b"<meta charset=tis-620>", &none), ("windows-874", Tentative));
    assert_eq!(sniffed(b"<META/CHARSET='UTF-16'>", &none), ("UTF-8", Tentative));
    assert_eq!(sniffed(b"<meta charset=x-user-defined >", &none), ("windows-1252", Tentative));
    let http = EncodingHints { transport: Some(label("tis-620")), ..none };
    assert_eq!(sniffed(b"<meta charset=utf-8>", &http), ("windows-874", Certain));
    assert_eq!(sniffed(b"\xEF\xBB\xBF<p>", &http), ("UTF-8", Certain));
    assert_eq!(sniffed(b"<\0?\0x\0", &none), ("UTF-16LE", Tentative));
    assert_eq!(sniffed(b"<?xml version='1.0' encoding='tis-620'?><p>", &none), ("windows-874", Tentative));
    let parent = EncodingHints { parent: Some(Encoding::UTF_16LE), ..thai };
    assert_eq!(sniffed(b"<p>", &parent), ("windows-874", Tentative));
    for (tag, name) in [("zh-Hant-HK", "Big5"), ("zh-TW", "Big5"), ("zh", "GBK"), ("ja", "Shift_JIS"), ("en", "windows-1252")] {
        assert_eq!(fallback_for_locale(tag).name(), name);
    }
}

/// A byte order mark, a declaration and Thai letters, all cut byte by byte.
#[test]
fn byte_stream_in_pieces() {
    let mut page = b"<!DOCTYPE html><meta charset=windows-874><p>\xE4\xBC\xE8".to_vec();
    page.extend(std::iter::repeat_n(b'x', 3000));
    for (bytes, want) in [(page, "ไผ่"), ("\u{FEFF}<p>ไผ่".as_bytes().to_vec(), "ไผ่"), (b"\xEF\xBB".to_vec(), "ï»")] {
        let mut whole = None;
        for size in [1, 5, 1000, 100_000] {
            let (mut stream, mut out) = (ByteStream::new(EncodingHints::default()), String::new());
            for piece in bytes.chunks(size) {
                stream.push(piece, &mut out);
            }
            stream.finish(&mut out);
            assert!(out.contains(want) && !out.contains('\u{FEFF}'), "{out}");
            assert_eq!(*whole.get_or_insert_with(|| out.clone()), out);
        }
    }
}
