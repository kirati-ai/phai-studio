# Writes src/intl/data/tznames.z: CLDR's time zone names for Intl.DateTimeFormat's timeZoneName,
# raw DEFLATE, for the locales of gen_dates.py and their chains to root:
#
#   M zone from to metazone     the metazone a zone uses from / to (UTC seconds, empty for open)
#   T tag cid                   a BCP 47 tag and its CLDR locale
#   P cid parent                the locale its names come from when it has none of its own
#   N cid metazone kind text    kind long.generic, long.standard, long.daylight, short.*
#   Z cid zone kind text        a zone's own name (Europe/London long.daylight "British Summer Time")
#
# A locale's lines are what differs from its parent's names; "∅∅∅" (CLDR's "no name here")
# leaves the name out for that locale and those below it.
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python -I tools/gen_tznames.py
import calendar
import os
import sys
import xml.etree.ElementTree as ET
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_dates as gd  # the locale list, the chain to root and the XML cache

OUT = os.path.join(gd.HERE, "..", "src", "intl", "data", "tznames.z")
NONE = "∅∅∅"


def secs(s):
    if not s:
        return ""
    d, t = s.split(" ")
    y, m, dd = (int(x) for x in d.split("-"))
    hms = [int(x) for x in t.split(":")] + [0, 0]
    return str(calendar.timegm((y, m, dd, hms[0], hms[1], hms[2])))


def names_in(el):
    out = {}
    for length in ("long", "short"):
        l = el.find(length)
        if l is None:
            continue
        for kind in ("generic", "standard", "daylight"):
            e = l.find(kind)
            if e is not None and e.text and e.get("draft") != "unconfirmed" and e.get("alt") is None:
                out[f"{length}.{kind}"] = e.text
    return out


def own(cid):
    r = gd.load(cid)
    out = {}
    if r is None:
        return out
    tzn = r.find("dates/timeZoneNames")
    if tzn is None:
        return out
    for mz in tzn.findall("metazone"):
        for k, v in names_in(mz).items():
            out[("N", mz.get("type"), k)] = v
    for z in tzn.findall("zone"):
        for k, v in names_in(z).items():
            out[("Z", z.get("type"), k)] = v
    return out


def root_aliases():
    """Root's aliases: (metazone, length) -> metazone whose names of that length it takes
    (British and Irish long names are GMT's where a locale has none of its own)."""
    out = {}
    tzn = gd.load("root").find("dates/timeZoneNames")
    for mz in tzn.findall("metazone"):
        for length in ("long", "short"):
            l = mz.find(length)
            a = l.find("alias") if l is not None else None
            if a is not None:
                out[(mz.get("type"), length)] = a.get("path").split("@type='")[1].split("'")[0]
    return out


ALIASES = root_aliases()
merged = {}


def names(cid):
    if cid not in merged:
        ch = gd.chain(cid)
        m = dict(names(ch[1])) if len(ch) > 1 else {}
        m.update(own(cid))
        for (mz, length), target in ALIASES.items():
            for kind in ("generic", "standard", "daylight"):
                k = ("N", mz, f"{length}.{kind}")
                t = ("N", target, f"{length}.{kind}")
                if k not in m and t in m:
                    m[k] = m[t]
        merged[cid] = m
    return merged[cid]


lines = []
meta = ET.parse(os.path.join(gd.CLDR, "supplemental", "metaZones.xml")).getroot()
for tz in meta.iter("timezone"):
    for u in tz.findall("usesMetazone"):
        lines.append(f"M\t{tz.get('type')}\t{secs(u.get('from'))}\t{secs(u.get('to'))}\t{u.get('mzone')}")
cids = []
for tag, cid in gd.LOCALES.items():
    lines.append(f"T\t{tag}\t{cid}")
    for c in gd.chain(cid):
        if c not in cids:
            cids.append(c)
for cid in cids:
    ch = gd.chain(cid)
    parent = ch[1] if len(ch) > 1 else None
    if parent:
        lines.append(f"P\t{cid}\t{parent}")
    mine = names(cid)
    base = names(parent) if parent else {}
    for k in sorted(mine):
        if base.get(k) != mine[k]:
            kind, what, nk = k
            lines.append(f"{kind}\t{cid}\t{what}\t{nk}\t{mine[k]}")
text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
open(OUT, "wb").write(z)
print(f"{OUT}: {len(cids)} locales, {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
