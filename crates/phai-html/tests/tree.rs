//! html5lib's tree construction tests, as web-platform-tests carries them (html/syntax/parsing/resources/*.dat):
//! each with scripting on and off unless it says which, whole and cut between all its characters.

mod common;

use common::dump;
use phai_html::{Context, Document, Name, Namespace, Options, Parser, QuirksMode, Step};

struct Test {
    data: String,
    context: Option<String>,
    scripting: Option<bool>,
    document: String,
}

fn read(file: &str) -> Vec<Test> {
    let path = format!("{}/tests/data/html5lib/tree-construction/{file}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap();
    let mut tests = Vec::new();
    let mut section = String::new();
    for line in text.split('\n') {
        let current = tests.last_mut();
        match line {
            "#data" => {
                tests.push(Test { data: String::new(), context: None, scripting: None, document: String::new() });
                section = line.to_string();
                continue;
            }
            "#errors" | "#new-errors" | "#document-fragment" | "#document" | "#description" => {
                section = line.to_string();
                continue;
            }
            "#script-on" | "#script-off" => {
                if let Some(t) = current {
                    t.scripting = Some(line == "#script-on");
                }
                continue;
            }
            _ => {}
        }
        let Some(test) = current else { continue };
        match section.as_str() {
            "#data" => {
                test.data.push_str(line);
                test.data.push('\n');
            }
            "#document-fragment" => test.context = Some(line.to_string()),
            "#document" => {
                test.document.push_str(line);
                test.document.push('\n');
            }
            _ => {}
        }
    }
    for test in &mut tests {
        test.data.pop();
        test.document.truncate(test.document.trim_end_matches('\n').len());
    }
    tests
}

fn parse(test: &Test, scripting: bool, cut: bool) -> String {
    let options = Options { scripting, ..Options::default() };
    let mut parser = match &test.context {
        None => Parser::new(Document::new(), options),
        Some(context) => {
            let (namespace, name) = match context.split_once(' ') {
                Some(("svg", name)) => (Namespace::Svg, name),
                Some(("math", name)) => (Namespace::MathMl, name),
                _ => (Namespace::Html, context.as_str()),
            };
            let context = Context {
                name: Name::new(name),
                namespace,
                attributes: Vec::new(),
                form: None,
                quirks: QuirksMode::NoQuirks,
            };
            Parser::fragment(Document::new(), options, context)
        }
    };
    if cut {
        for c in test.data.chars() {
            parser.push(c);
            while parser.run() != Step::NeedsInput {}
        }
    } else {
        parser.push(test.data.as_str());
        while parser.run() != Step::NeedsInput {}
    }
    parser.end();
    let document = parser.into_sink();
    let top = match test.context {
        Some(_) => document.first_child(document.root()).unwrap(),
        None => document.root(),
    };
    let mut text = dump(&document, top);
    text.pop();
    text
}

#[test]
fn html5lib() {
    let directory = format!("{}/tests/data/html5lib/tree-construction", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<String> = std::fs::read_dir(directory)
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .filter(|f| f.ends_with(".dat"))
        .collect();
    files.sort();
    let (mut all, mut failures) = (0, Vec::new());
    for file in files {
        // The scripts of scripted_*.dat change the tree: they need JavaScript.
        let scripted = file.starts_with("scripted_");
        let (mut passed, mut failed) = (0, 0);
        for test in read(&file) {
            let modes = match test.scripting {
                Some(on) => vec![on],
                None => vec![false, true],
            };
            let mut ok = true;
            for scripting in modes {
                for cut in [false, true] {
                    let got = parse(&test, scripting, cut);
                    if got != test.document {
                        if ok && !scripted {
                            println!(
                                "{file} (scripting {scripting}, cut {cut}, {:?})\n{}\n--- want\n{}\n--- got\n{got}\n",
                                test.context, test.data, test.document
                            );
                        }
                        ok = false;
                    }
                }
            }
            passed += ok as usize;
            failed += !ok as usize;
        }
        println!("{file}: {passed} of {}", passed + failed);
        if !scripted {
            all += passed;
            if failed > 0 {
                failures.push((file, failed));
            }
        }
    }
    // Not yet: an option's content cloned into `<selectedcontent>` as the option is popped (the select
    // element's part of the standard); everything else of html5lib's passes.
    assert_eq!(failures, [("webkit02.dat".to_string(), 4)]);
    assert_eq!(all, 1963);
}
