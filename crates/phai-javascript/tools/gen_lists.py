# Writes src/intl/data/lists.z: CLDR's list patterns for Intl.ListFormat, raw DEFLATE, one line
# per locale (those of gen_dates.py and every base language CLDR has), type and part, resolved through the locale's chain to root and root's aliases
# (standard-short -> standard, or-narrow -> or-short -> or, unit-narrow -> unit-short ...).
#
#   L loc type part pattern      type standard|standard-short|...|unit-narrow, part start|middle|end|2
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python tools/gen_lists.py
import os
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_dates as gd  # the locale list, the chain to root and the XML cache

OUT = os.path.join(gd.HERE, "..", "src", "intl", "data", "lists.z")
TYPES = ["standard", "standard-short", "standard-narrow", "or", "or-short", "or-narrow", "unit", "unit-short", "unit-narrow"]
PARTS = ["start", "middle", "end", "2"]


def pattern_el(root, typ):
    lp = root.find("listPatterns")
    if lp is None:
        return None
    for p in lp.findall("listPattern"):
        if (p.get("type") or "standard") == typ:
            return p
    return None


def resolve(cid, typ, part, depth=0):
    for c in gd.chain(cid):
        r = gd.load(c)
        if r is None:
            continue
        p = pattern_el(r, typ)
        if p is None:
            continue
        for e in p.findall("listPatternPart"):
            if e.get("type") == part and gd.ok(e):
                return e.text
        a = p.find("alias")
        if a is not None and depth < 8:
            path = a.get("path")
            target = path.split("@type='")[1].split("'")[0] if "@type=" in path else "standard"
            return resolve(cid, target, part, depth + 1)
    return None


# Every locale the other formats have, and every base language CLDR has a file for.
locs = dict(gd.LOCALES)
for f in sorted(os.listdir(os.path.join(gd.CLDR, "main"))):
    cid = f[:-4]
    if f.endswith(".xml") and "_" not in cid and cid != "root":
        locs.setdefault(cid, cid)
lines = []
for loc, cid in locs.items():
    for t in TYPES:
        for part in PARTS:
            v = resolve(cid, t, part)
            if v is None:
                sys.exit(f"no {t} {part} for {loc}")
            if "\t" in v or "\n" in v:
                sys.exit(f"tab or newline in {loc} {t} {part}")
            lines.append(f"L\t{loc}\t{t}\t{part}\t{v}")
text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
open(OUT, "wb").write(z)
print(f"{OUT}: {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
