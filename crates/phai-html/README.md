# phai-html

Phai's own HTML parser, written from the WHATWG HTML and Encoding Standards (as of 2026-12-19). No dependencies, no
unsafe code, nothing of a browser in it: any Phai program may use it. Phai License 1.1.

## Using it

```toml
[dependencies]
phai-html = { path = "../phai-studio/crates/phai-html" }
```

- **HTML in, a tree out, HTML again:** `Document::parse(text)`, `Document::parse_bytes(bytes)` (finds the encoding, among
  them windows-874 / TIS-620), `Document::parse_fragment(text, "div")`; then `elements`, `text`, `attribute`,
  `element_mut`, `detach`, and `to_html`, `inner_html`, `outer_html`. `examples/clean.rs` is a whole small program.
- **A program with its own DOM:** implement `TreeSink` and drive a `Parser`: text in pieces, cut anywhere, stopping at scripts.
- **The parts alone:** `tokenizer`, `encoding`, `writer::HtmlWriter`.

Parsing does not make a page safe to show: a program that shows HTML from outside must remove what it does not allow.

## Tests

`cargo test --offline` in this folder. 2026-12-19, html5lib-tests (`tests/data/html5lib`, MIT, its LICENSE beside it):

| Suite | Passed | What is left |
|---|---|---|
| tree construction | 1,963 of 1,967 | 4: `<selectedcontent>` (an option's content copied into the button) is not done yet |
| its `scripted_*` files | 0 of 6, not counted above | they need JavaScript |
| tokenizer | all that can be run | 4 hold lone surrogates, which a Rust string cannot; 16 give an error's column differently from the standard |
| encoding | all | |

Each tree test runs whole and one character at a time, with the same tree. `tests/hard.rs`: deep nesting (30,000 levels;
`PHAI_HTML_DEEP=200000` was run once), misnesting and random input (`PHAI_FUZZ_ROUNDS` makes it longer).

Not done yet: a comparison with another parser over real pages, speed, and the browser's switch.
Tables come from the standards' data: `tools/gen_tables.py`.
