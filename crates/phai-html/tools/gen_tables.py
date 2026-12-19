#!/usr/bin/env python3
"""Writes the crate's tables from the standards' own data files.

Put these in tools/data/ (not in git), then run `python tools/gen_tables.py`:
  entities.json   https://html.spec.whatwg.org/entities.json
  encodings.json  https://encoding.spec.whatwg.org/encodings.json
  indexes.json    https://encoding.spec.whatwg.org/indexes.json

Writes src/entities_table.rs, src/encoding/labels.rs and src/encoding/*.bin.
"""
import json, os, struct

here = os.path.dirname(os.path.abspath(__file__))
data = lambda n: json.load(open(os.path.join(here, "data", n), encoding="utf-8"))
src = os.path.join(here, "..", "src")
HEAD = "// Written by tools/gen_tables.py from %s. Do not edit by hand.\n\n"


def write(path, text):
    with open(os.path.join(src, path), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


# Named character references, sorted by bytes, without the leading '&'.
ents = sorted((k[1:].encode(), v["codepoints"]) for k, v in data("entities.json").items())
out = [HEAD % "https://html.spec.whatwg.org/entities.json"]
out.append("/// (name without `&`, first code point, second code point or 0), sorted by the name's bytes.\n")
out.append("#[rustfmt::skip]\npub(crate) static ENTITIES: [(&str, u32, u32); %d] = [\n" % len(ents))
for n, c in ents:
    assert 1 <= len(c) <= 2
    out.append('    ("%s", 0x%X, 0x%X),\n' % (n.decode(), c[0], c[1] if len(c) > 1 else 0))
out.append("];\n")
write("entities_table.rs", "".join(out))

# Encodings, their labels, and the single-byte tables.
idx = data("indexes.json")
names, labels, single = [], [], []
for group in data("encodings.json"):
    for e in group["encodings"]:
        i = len(names)
        names.append(e["name"])
        labels += [(l, i) for l in e["labels"]]
        if group["heading"].startswith("Legacy single-byte"):
            single.append(i)
labels.sort()
out = [HEAD % "https://encoding.spec.whatwg.org/encodings.json"]
out.append("pub(crate) static NAMES: [&str; %d] = [\n" % len(names))
out += ['    "%s",\n' % n for n in names]
out.append("];\n\n/// (label in lower case, index into `NAMES`), sorted by label.\n")
out.append("pub(crate) static LABELS: [(&str, u8); %d] = [\n" % len(labels))
out += ['    ("%s", %d),\n' % l for l in labels]
out.append("];\n")
assert single == list(range(1, 1 + len(single))), "single-byte encodings follow UTF-8"
out.append("\n/// The single-byte encodings are 1 to this, in `NAMES`' order and in single-byte.bin's.\n")
out.append("pub(crate) const LAST_SINGLE_BYTE: u8 = %d;\n" % single[-1])
write("encoding/labels.rs", "".join(out))


def bin16(name, table):
    assert all(c is None or 0 < c < 0x10000 for c in table), name
    with open(os.path.join(src, "encoding", name), "wb") as f:
        f.write(b"".join(struct.pack("<H", c or 0) for c in table))


table = []
for i in single:
    n = names[i].lower()
    t = idx["iso-8859-8" if n == "iso-8859-8-i" else n]
    assert len(t) == 128
    table += t
bin16("single-byte.bin", table)
bin16("gb18030.bin", idx["gb18030"])
bin16("jis0208.bin", idx["jis0208"])
bin16("jis0212.bin", idx["jis0212"])
bin16("euc-kr.bin", idx["euc-kr"])
with open(os.path.join(src, "encoding", "big5.bin"), "wb") as f:
    f.write(b"".join(struct.pack("<I", c or 0)[:3] for c in idx["big5"]))
with open(os.path.join(src, "encoding", "gb18030-ranges.bin"), "wb") as f:
    f.write(b"".join(struct.pack("<II", p, c) for p, c in idx["gb18030-ranges"]))
