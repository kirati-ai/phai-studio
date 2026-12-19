//! html5lib-tests tokenizer/*.test: tokens, and parse errors with their places, each text whole and cut between all
//! its characters.

use std::collections::BTreeMap;

use phai_html::tokenizer::{Next, ParseError, Position, TextMode, Token, TokenSink, Tokenizer};
use phai_html::Name;

/// As much of JSON as the tests need.
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(u32),
    /// UTF-16, as JSON's escapes are: some of the tests have halves of pairs.
    Text(Vec<u16>),
    List(Vec<Json>),
    Map(BTreeMap<String, Json>),
}

impl Json {
    fn read(bytes: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Json {
        while bytes.next_if(|c| c.is_whitespace()).is_some() {}
        match *bytes.peek().unwrap() {
            '"' => {
                bytes.next();
                let mut text = Vec::new();
                loop {
                    let c = match bytes.next().unwrap() {
                        '"' => return Json::Text(text),
                        '\\' => match bytes.next().unwrap() {
                            'u' => {
                                let hex: String = bytes.take(4).collect();
                                text.push(u16::from_str_radix(&hex, 16).unwrap());
                                continue;
                            }
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            'f' => '\u{C}',
                            'b' => '\u{8}',
                            c => c,
                        },
                        c => c,
                    };
                    text.extend_from_slice(c.encode_utf16(&mut [0; 2]));
                }
            }
            '[' | '{' => {
                let map = bytes.next() == Some('{');
                let (mut list, mut fields) = (Vec::new(), BTreeMap::new());
                loop {
                    while bytes.next_if(|c| c.is_whitespace() || *c == ',').is_some() {}
                    if bytes.next_if(|c| matches!(c, ']' | '}')).is_some() {
                        return if map { Json::Map(fields) } else { Json::List(list) };
                    }
                    let item = Json::read(bytes);
                    if map {
                        while bytes.next_if(|c| c.is_whitespace() || *c == ':').is_some() {}
                        fields.insert(item.text(), Json::read(bytes));
                    } else {
                        list.push(item);
                    }
                }
            }
            _ => {
                let mut word = String::new();
                while let Some(c) = bytes.next_if(|c| c.is_ascii_alphanumeric()) {
                    word.push(c);
                }
                match word.as_str() {
                    "null" => Json::Null,
                    "true" => Json::Bool(true),
                    "false" => Json::Bool(false),
                    number => Json::Number(number.parse().unwrap()),
                }
            }
        }
    }

    fn get(&self, name: &str) -> Option<&Json> {
        match self {
            Json::Map(fields) => fields.get(name),
            _ => None,
        }
    }

    fn list(&self) -> &[Json] {
        match self {
            Json::List(list) => list,
            _ => &[],
        }
    }

    fn number(&self) -> u32 {
        match self {
            Json::Number(n) => *n,
            _ => panic!("no number"),
        }
    }

    fn utf16(&self) -> &[u16] {
        match self {
            Json::Text(text) => text,
            _ => panic!("no text: {self:?}"),
        }
    }

    fn text(&self) -> String {
        String::from_utf16_lossy(self.utf16())
    }

    /// "doubleEscaped": `\u` escapes inside the text itself.
    fn unescape(&self) -> Json {
        match self {
            Json::Text(text) => {
                let (mut out, mut at) = (Vec::new(), 0);
                while at < text.len() {
                    if text[at] == b'\\' as u16 && text.get(at + 1) == Some(&(b'u' as u16)) {
                        let hex = String::from_utf16_lossy(&text[at + 2..at + 6]);
                        out.push(u16::from_str_radix(&hex, 16).unwrap());
                        at += 6;
                    } else {
                        out.push(text[at]);
                        at += 1;
                    }
                }
                Json::Text(out)
            }
            Json::List(list) => Json::List(list.iter().map(Json::unescape).collect()),
            Json::Map(fields) => Json::Map(fields.iter().map(|(k, v)| (k.clone(), v.unescape())).collect()),
            other => other.clone(),
        }
    }
}

#[derive(Default)]
struct Collect {
    /// As the tests write them; text joined.
    tokens: Vec<String>,
    text: String,
    errors: Vec<(String, u32, u32)>,
}

impl Collect {
    fn end_text(&mut self) {
        if !self.text.is_empty() {
            self.tokens.push(format!("Character {:?}", std::mem::take(&mut self.text)));
        }
    }
}

impl TokenSink for Collect {
    fn token(&mut self, token: Token<'_>, _at: Position) -> Next {
        if let Token::Text(text) = token {
            self.text.push_str(text);
            return Next::Continue;
        }
        self.end_text();
        self.tokens.push(match token {
            Token::StartTag(tag) => {
                let attributes: BTreeMap<String, String> =
                    tag.attributes.iter().map(|a| (a.name.to_string(), a.value.clone())).collect();
                assert_eq!(attributes.len(), tag.attributes.len());
                format!("StartTag {:?} {attributes:?} {}", tag.name.as_str(), tag.self_closing)
            }
            Token::EndTag(tag) => format!("EndTag {:?}", tag.name.as_str()),
            Token::Comment(data) => format!("Comment {data:?}"),
            Token::ProcessingInstruction { target, data } => format!("ProcessingInstruction {target:?} {data:?}"),
            Token::Doctype(d) => {
                format!("DOCTYPE {:?} {:?} {:?} {}", d.name, d.public_id, d.system_id, !d.force_quirks)
            }
            Token::Text(_) | Token::Eof => return Next::Continue,
        });
        Next::Continue
    }

    fn wants_errors(&self) -> bool {
        true
    }

    fn error(&mut self, error: ParseError) {
        self.errors.push((error.code.to_string(), error.at.line, error.at.column));
    }
}

fn expected(token: &Json) -> String {
    let token = token.list();
    let id = |j: &Json| if *j == Json::Null { None } else { Some(j.text()) };
    match token[0].text().as_str() {
        "StartTag" => {
            let Json::Map(attributes) = &token[2] else { panic!() };
            let attributes: BTreeMap<_, _> = attributes.iter().map(|(k, v)| (k.clone(), v.text())).collect();
            format!("StartTag {:?} {attributes:?} {}", token[1].text(), token.get(3) == Some(&Json::Bool(true)))
        }
        "DOCTYPE" => {
            let ok = token[4] == Json::Bool(true);
            format!("DOCTYPE {:?} {:?} {:?} {ok}", id(&token[1]), id(&token[2]), id(&token[3]))
        }
        "ProcessingInstruction" => format!("ProcessingInstruction {:?} {:?}", token[1].text(), token[2].text()),
        kind => format!("{kind} {:?}", token[1].text()),
    }
}

fn mode(state: &str) -> TextMode {
    match state {
        "Data state" => TextMode::Data,
        "PLAINTEXT state" => TextMode::Plaintext,
        "RCDATA state" => TextMode::Rcdata,
        "RAWTEXT state" => TextMode::Rawtext,
        "Script data state" => TextMode::ScriptData,
        "CDATA section state" => TextMode::Cdata,
        _ => panic!("no state {state}"),
    }
}

fn tokenize(input: &str, mode: TextMode, last_start_tag: Option<&str>, cut: bool) -> Collect {
    let mut sink = Collect::default();
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_mode(mode);
    if let Some(name) = last_start_tag {
        tokenizer.set_last_start_tag(Name::new(name));
    }
    if cut {
        for c in input.chars() {
            let (read, paused) = tokenizer.feed(&mut sink, c.encode_utf8(&mut [0; 4]));
            assert_eq!((read, paused), (c.len_utf8(), false));
        }
    } else {
        assert_eq!(tokenizer.feed(&mut sink, input), (input.len(), false));
    }
    tokenizer.end(&mut sink);
    sink.end_text();
    sink
}

/// Returns tests passed, with their errors right, and failed; prints what failed.
fn run(file: &str) -> (usize, usize, usize) {
    let path = format!("{}/tests/data/html5lib/tokenizer/{file}.test", env!("CARGO_MANIFEST_DIR"));
    let json = Json::read(&mut std::fs::read_to_string(path).unwrap().chars().peekable());
    let (mut passed, mut errors_right, mut failed) = (0, 0, 0);
    for test in json.get("tests").unwrap_or_else(|| panic!("{file}")).list() {
        let test = if test.get("doubleEscaped").is_some() { test.unescape() } else { test.clone() };
        let input = test.get("input").unwrap().utf16();
        let name = test.get("description").unwrap().text();
        let Ok(input) = String::from_utf16(input) else {
            // Half of a surrogate pair: it cannot be in Rust's text. What comes from bytes never has one, and a
            // DOM whose strings do (JavaScript's) has to make them U+FFFD.
            failed += 1;
            continue;
        };
        let mut want: Vec<String> = Vec::new();
        for token in test.get("output").unwrap().list() {
            want.push(expected(token));
        }
        let mut want_errors: Vec<_> = test.get("errors").map_or(&[][..], Json::list).iter().map(|e| {
            let at = |name| e.get(name).unwrap().number();
            (e.get("code").unwrap().text(), at("line"), at("col"))
        }).collect();
        want_errors.sort();
        let data = [Json::Text("Data state".encode_utf16().collect())];
        let states = test.get("initialStates").map_or(&data[..], Json::list);
        let last = test.get("lastStartTag").map(Json::text);
        let (mut ok, mut errors_ok) = (true, true);
        for state in states {
            let state = state.text();
            for cut in [false, true] {
                let got = tokenize(&input, mode(&state), last.as_deref(), cut);
                let mut got_errors = got.errors;
                got_errors.sort();
                if got.tokens != want {
                    println!("{file}: {name} [{state}, cut {cut}] {input:?}\n  want {want:?}\n  got  {:?}", got.tokens);
                    ok = false;
                } else if got_errors != want_errors {
                    println!("{file}: {name} [{state}, cut {cut}] {input:?}\n  want {want_errors:?}\n  got  {got_errors:?}");
                    errors_ok = false;
                }
            }
        }
        passed += ok as usize;
        failed += !ok as usize;
        errors_right += (ok && errors_ok) as usize;
    }
    (passed, errors_right, failed)
}

#[test]
fn html5lib() {
    let mut wrong = Vec::new();
    // Passed; of them with every error right; failed.
    for (file, want) in [
        ("contentModelFlags", (14, 14, 0)),
        ("domjs", (40, 40, 0)),
        ("entities", (80, 80, 0)),
        ("escapeFlag", (5, 5, 0)),
        ("namedEntities", (4210, 4210, 0)),
        ("numericEntities", (336, 336, 0)),
        ("pendingSpecChanges", (1, 1, 0)),
        ("test1", (69, 69, 0)),
        ("test2", (46, 46, 0)),
        // The 16 without every error right: `<?a a` and the like, unfinished at the end of the input. The file
        // has the error at column 4, where `<?a` alone ends; the standard gives it at the end of the input.
        ("test3", (1606, 1590, 0)),
        ("test4", (85, 85, 0)),
        ("unicodeChars", (323, 323, 0)),
        // The four others hold lone surrogates, which a Rust string cannot: not run.
        ("unicodeCharsProblematic", (1, 1, 4)),
        // xmlViolation.test is not for HTML parsers: it asks for a tree that is made XML's.
    ] {
        let got = run(file);
        println!("{file}: {got:?}");
        if got != want {
            wrong.push(format!("{file}: want {want:?}, got {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Places between the two halves of every look ahead, and text given back right before a token that pauses.
#[test]
fn pause_gives_the_rest_back() {
    struct Pausing(Collect);
    impl TokenSink for Pausing {
        fn token(&mut self, token: Token<'_>, at: Position) -> Next {
            let pause = matches!(token, Token::StartTag(_) | Token::EndTag(_));
            self.0.token(token, at);
            if pause {
                Next::Pause
            } else {
                Next::Continue
            }
        }
    }
    let text = "a&nota<b>x&am<i a=1>&notit;</i><!DOCT><p>";
    let mut sink = Pausing(Collect::default());
    let mut tokenizer = Tokenizer::new();
    let (mut at, mut pauses) = (0, 0);
    while at < text.len() {
        let (read, paused) = tokenizer.feed(&mut sink, &text[at..]);
        at += read;
        pauses += paused as usize;
        assert!(!paused || text[..at].ends_with('>'));
    }
    tokenizer.end(&mut sink);
    assert_eq!(pauses, 4);
    sink.0.end_text();
    assert_eq!(sink.0.tokens, tokenize(text, TextMode::Data, None, true).tokens);
}
