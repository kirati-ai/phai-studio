# Writes src/intl/data/thaiwords.z: the Thai words for word breaking, raw DEFLATE, one per
# line: the Thai words of CLDR 49 (annotations, annotationsDerived, main and subdivisions
# th.xml: names of languages, places, units, emoji keywords) and tools/thai_common.txt.
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python tools/gen_thaiwords.py
import os
import re
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
CLDR = os.path.join(HERE, "cldr", "49", "common")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "thaiwords.z")
THAI = re.compile(r"[ก-ฮเ-ไ][ก-๎]*")
MARKS = set(chr(c) for c in [0x0E31, *range(0x0E34, 0x0E3B), *range(0x0E47, 0x0E4F)])


def good(w):
    # A word starts with a consonant or a leading vowel, does not end with a leading vowel,
    # and is at least two characters.
    return len(w) >= 2 and THAI.fullmatch(w) and not ("เ" <= w[-1] <= "ไ")


words = set()
for f in ["annotations/th.xml", "annotationsDerived/th.xml", "main/th.xml", "subdivisions/th.xml"]:
    p = os.path.join(CLDR, f)
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    t = open(p, encoding="utf-8").read()
    for m in re.finditer(r">([^<]*)<", t):
        for part in m.group(1).split("|"):
            for w in part.split():
                w = w.strip()
                if good(w):
                    words.add(w)
for line in open(os.path.join(HERE, "thai_common.txt"), encoding="utf-8"):
    w = line.strip()
    if w and not w.startswith("#") and good(w):
        words.add(w)
text = "\n".join(sorted(words)).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
with open(OUT, "wb") as f:
    f.write(z)
print(f"{OUT}: {len(words)} words, {len(text)} bytes, {len(z)} compressed")
