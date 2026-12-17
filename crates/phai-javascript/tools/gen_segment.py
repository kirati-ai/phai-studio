# Writes src/intl/data/segment.z: the UAX #29 break properties (Grapheme_Cluster_Break,
# Word_Break, Sentence_Break), Extended_Pictographic and Indic_Conjunct_Break, as ranges,
# raw DEFLATE:
#
#   G start end value      Grapheme_Cluster_Break (hex code points)
#   W start end value      Word_Break
#   S start end value      Sentence_Break
#   P start end            Extended_Pictographic
#   I start end value      Indic_Conjunct_Break (Linker, Consonant, Extend)
#
# From https://www.unicode.org/Public/17.0.0/ucd/ (auxiliary/*BreakProperty.txt,
# emoji/emoji-data.txt, DerivedCoreProperties.txt; tools/ucd/17.0.0, not in git).
# Run: python tools/gen_segment.py
import os
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
UCD = os.path.join(HERE, "ucd", "17.0.0")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "segment.z")


def read(path, want=None):
    p = os.path.join(UCD, path)
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    out = []
    for line in open(p, encoding="utf-8"):
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        f = [x.strip() for x in line.split(";")]
        r = f[0].split("..")
        a = int(r[0], 16)
        b = int(r[1], 16) if len(r) > 1 else a
        if want is not None and not want(f):
            continue
        out.append((a, b, f[1:]))
    return out


def merged(items):
    items.sort()
    out = []
    for a, b, v in items:
        if out and out[-1][2] == v and out[-1][1] + 1 == a:
            out[-1] = (out[-1][0], b, v)
        else:
            out.append((a, b, v))
    return out


lines = []
for tag, path in [("G", "auxiliary/GraphemeBreakProperty.txt"), ("W", "auxiliary/WordBreakProperty.txt"),
                  ("S", "auxiliary/SentenceBreakProperty.txt")]:
    for a, b, v in merged([(a, b, f[0]) for a, b, f in read(path)]):
        lines.append(f"{tag}\t{a:x}\t{b:x}\t{v}")
for a, b, _ in merged([(a, b, "") for a, b, f in read("emoji/emoji-data.txt", lambda f: f[1] == "Extended_Pictographic")]):
    lines.append(f"P\t{a:x}\t{b:x}")
for a, b, v in merged([(a, b, f[1]) for a, b, f in read("DerivedCoreProperties.txt", lambda f: f[1] == "InCB")]):
    lines.append(f"I\t{a:x}\t{b:x}\t{v}")

text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
with open(OUT, "wb") as f:
    f.write(z)
print(f"{OUT}: {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
