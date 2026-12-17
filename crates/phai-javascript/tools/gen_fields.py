# Writes src/intl/data/fields.z: CLDR's date fields, raw DEFLATE, for Intl.RelativeTimeFormat
# (relative words and patterns) and Intl.DisplayNames' dateTimeField (field names). One line per
# locale (those of gen_dates.py and every base language CLDR has), field and key:
#
#   F loc field key value
#       field  year, year-short, year-narrow, quarter..., second, era, week, weekday, dayperiod, zone
#       key    d (display name), r-1 / r0 / r1... (relative words: yesterday, today, tomorrow),
#              f:one / p:other... (future and past patterns by plural category)
#
# Each item is resolved through the locale's chain to root and root's aliases (day-short ->
# day). A -short item equal to the long one, or a -narrow equal to the -short, is left out: the
# reader falls back narrow -> short -> long.
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python -I tools/gen_fields.py
import os
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_dates as gd  # the locale list, the chain to root and the XML cache

OUT = os.path.join(gd.HERE, "..", "src", "intl", "data", "fields.z")
UNITS = ["year", "quarter", "month", "week", "day", "hour", "minute", "second"]
NAMES = ["era", "weekday", "dayperiod", "zone"]
COUNTS = ["zero", "one", "two", "few", "many", "other"]
KEYS = ["d"] + [f"r{i}" for i in range(-3, 4)] + [f"{t}:{c}" for t in "fp" for c in COUNTS]

fcache = {}


def field(cid, ftype):
    k = (cid, ftype)
    if k not in fcache:
        r = gd.load(cid)
        el = None
        if r is not None:
            fs = r.find("dates/fields")
            if fs is not None:
                for f in fs.findall("field"):
                    if f.get("type") == ftype and f.get("alt") is None:
                        el = f
                        break
        fcache[k] = el
    return fcache[k]


def item(f, key):
    if key == "d":
        for e in f.findall("displayName"):
            if gd.ok(e):
                return e.text
        return None
    if key[0] == "r":
        for e in f.findall("relative"):
            if e.get("type") == key[1:] and gd.ok(e):
                return e.text
        return None
    t = "future" if key[0] == "f" else "past"
    for rt in f.findall("relativeTime"):
        if rt.get("type") == t:
            for e in rt.findall("relativeTimePattern"):
                if e.get("count") == key[2:] and gd.ok(e):
                    return e.text
    return None


def resolve(cid, ftype, key, depth=0):
    for c in gd.chain(cid):
        f = field(c, ftype)
        if f is None:
            continue
        v = item(f, key)
        if v is not None:
            return v
        a = f.find("alias")
        if a is not None and depth < 8:
            target = a.get("path").split("@type='")[1].split("'")[0]
            return resolve(cid, target, key, depth + 1)
    return None


locs = dict(gd.LOCALES)
for f in sorted(os.listdir(os.path.join(gd.CLDR, "main"))):
    cid = f[:-4]
    if f.endswith(".xml") and "_" not in cid and cid != "root":
        locs.setdefault(cid, cid)
lines = []
for loc, cid in locs.items():
    for base in UNITS + NAMES:
        keys = KEYS if base in UNITS else ["d"]
        got = {}
        for style in ["", "-short", "-narrow"]:
            for key in keys:
                v = resolve(cid, base + style, key)
                if v is None:
                    continue
                if "\t" in v or "\n" in v:
                    sys.exit(f"tab or newline in {loc} {base}{style} {key}")
                fallback = got.get(("-short" if style == "-narrow" else "", key)) if style else None
                got[(style, key)] = v
                if style and v == fallback:
                    continue
                lines.append(f"F\t{loc}\t{base}{style}\t{key}\t{v}")
text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
open(OUT, "wb").write(z)
print(f"{OUT}: {len(locs)} locales, {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
