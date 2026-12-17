# Writes src/intl/data/numbers.z: what Intl.NumberFormat, PluralRules and DateTimeFormat need of
# each locale this engine formats for (in full for LOCALES, the light set for every other base
# language), from CLDR's main/*.xml with the locale's parents merged
# (parentLocales of supplementalData.xml, then the truncation chain, then root), raw DEFLATE:
#
#   S  loc key value            number symbols of latn (decimal, group, percentSign...)
#   P  loc kind pattern         decimal, percent, scientific, currency, accounting, and the
#                               alphaNextToNumber forms of the currency ones
#   CP loc short|long type count pattern     compact decimal patterns
#   CC loc type count pattern                compact currency patterns (short)
#   CY loc code field value     currency symbol / narrow / name / name-<count>
#   CU loc count pattern        currency unit pattern ("{0} {1}")
#   U  loc unit length key value   unit patterns: count-<c>, per, name
#   PER loc length pattern      compound "per" pattern
#   MG loc digits               minimumGroupingDigits
#   M  loc range|approximately pattern   miscPatterns
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; taken
# 2026-12-17; not in git). Run: python tools/gen_numbers.py
import os
import sys
import zlib
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
CLDR = os.path.join(HERE, "cldr", "49", "common")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "numbers.z")

# BCP 47 tag -> CLDR id.
LOCALES = {
    "en": "en", "en-US": "en_US", "en-GB": "en_GB", "en-IN": "en_IN",
    "th": "th", "th-TH": "th_TH",
    "de": "de", "de-DE": "de_DE", "ja": "ja", "ja-JP": "ja_JP", "ko": "ko", "ko-KR": "ko_KR",
    "zh": "zh", "zh-TW": "zh_Hant_TW", "zh-Hant-TW": "zh_Hant_TW", "zh-Hant": "zh_Hant",
    "pt": "pt", "pt-PT": "pt_PT",
}

UNITS = [
    "acre", "bit", "byte", "celsius", "centimeter", "day", "degree", "fahrenheit", "fluid-ounce", "foot", "gallon",
    "gigabit", "gigabyte", "gram", "hectare", "hour", "inch", "kilobit", "kilobyte", "kilogram", "kilometer", "liter",
    "megabit", "megabyte", "meter", "microsecond", "mile", "mile-scandinavian", "milliliter", "millimeter",
    "millisecond", "minute", "month", "nanosecond", "ounce", "percent", "petabyte", "pound", "second", "stone",
    "terabit", "terabyte", "week", "yard", "year",
]


def need(p):
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    return p


parents = {}
sd = ET.parse(need(os.path.join(CLDR, "supplemental", "supplementalData.xml"))).getroot()
for pl in sd.iter("parentLocale"):
    if pl.get("component"):
        continue
    for l in pl.get("locales").split():
        parents[l] = pl.get("parent")


def chain(cid):
    out = []
    while cid and cid != "root":
        out.append(cid)
        if cid in parents:
            cid = parents[cid]
        elif "_" in cid:
            cid = cid.rsplit("_", 1)[0]
        else:
            cid = "root"
    out.append("root")
    return out


cache = {}


def load(cid):
    if cid not in cache:
        p = os.path.join(CLDR, "main", cid + ".xml")
        cache[cid] = ET.parse(p).getroot() if os.path.exists(p) else None
    return cache[cid]


def first(roots, path, pred=None):
    for r in roots:
        if r is None:
            continue
        for e in r.findall(path):
            if e.get("draft") == "unconfirmed":
                continue
            if pred is None or pred(e):
                if e.text is not None:
                    return e.text
    return None


def no_alt(e):
    return e.get("alt") is None


# Every other base language CLDR has gets the light set: symbols, patterns, grouping, compact
# patterns and currency unit patterns, without the currency and unit names (the bulk of a
# locale; there the ISO code stands for the currency, and units take root's patterns).
FULL = set(LOCALES)
ALL = dict(LOCALES)
for f in sorted(os.listdir(os.path.join(CLDR, "main"))):
    cid = f[:-4]
    if f.endswith(".xml") and "_" not in cid and cid != "root":
        ALL.setdefault(cid.replace("_", "-"), cid)

lines = []
for tag, cid in ALL.items():
    roots = [load(c) for c in chain(cid)]
    for key in ["decimal", "group", "percentSign", "plusSign", "minusSign", "exponential", "infinity", "nan",
                "approximatelySign", "perMille", "timeSeparator"]:
        v = first(roots, f"numbers/symbols[@numberSystem='latn']/{key}", no_alt)
        if v is not None:
            lines.append(f"S\t{tag}\t{key}\t{v}")
    for typ in ["range", "approximately"]:
        v = first(roots, "numbers/miscPatterns[@numberSystem='latn']/pattern", lambda e, t=typ: e.get("type") == t)
        if v:
            lines.append(f"M\t{tag}\t{typ}\t{v}")
    mg = first(roots, "numbers/minimumGroupingDigits")
    lines.append(f"MG\t{tag}\t{mg or '1'}")
    pats = {
        "decimal": "numbers/decimalFormats[@numberSystem='latn']/decimalFormatLength/decimalFormat/pattern",
        "percent": "numbers/percentFormats[@numberSystem='latn']/percentFormatLength/percentFormat/pattern",
        "scientific": "numbers/scientificFormats[@numberSystem='latn']/scientificFormatLength/scientificFormat/pattern",
    }
    for kind, path in pats.items():
        # Only the patterns of the length with no type (the default length).
        v = None
        for r in roots:
            if r is None:
                continue
            for fl in r.findall(path.rsplit("/", 3)[0]):
                if fl.get("type") is not None:
                    continue
                for pe in fl.iter("pattern"):
                    if pe.get("type") is None and pe.get("alt") is None:
                        v = pe.text
                        break
                if v:
                    break
            if v:
                break
        if v:
            lines.append(f"P\t{tag}\t{kind}\t{v}")
    for typ in ["standard", "accounting"]:
        for alt in [None, "alphaNextToNumber", "noCurrency"]:
            v = None
            for r in roots:
                if r is None:
                    continue
                for cfl in r.findall("numbers/currencyFormats[@numberSystem='latn']/currencyFormatLength"):
                    if cfl.get("type") is not None:
                        continue
                    for cf in cfl.findall("currencyFormat"):
                        if cf.get("type") != typ:
                            continue
                        for pe in cf.findall("pattern"):
                            if pe.get("alt") == alt and pe.get("draft") != "unconfirmed":
                                v = pe.text
                if v:
                    break
            if v:
                name = {"standard": "currency", "accounting": "accounting"}[typ] + ({None: "", "alphaNextToNumber": "Alpha", "noCurrency": "None"}[alt])
                lines.append(f"P\t{tag}\t{name}\t{v}")
    # Compact decimal: the nearest locale that has the length.
    for length in ["short", "long"]:
        for r in roots:
            if r is None:
                continue
            got = False
            for dfl in r.findall("numbers/decimalFormats[@numberSystem='latn']/decimalFormatLength"):
                if dfl.get("type") != length:
                    continue
                for pe in dfl.iter("pattern"):
                    if pe.get("type") and pe.get("alt") is None:
                        lines.append(f"CP\t{tag}\t{length}\t{pe.get('type')}\t{pe.get('count') or 'other'}\t{pe.text}")
                        got = True
            if got:
                break
    for r in roots:
        if r is None:
            continue
        got = False
        for cfl in r.findall("numbers/currencyFormats[@numberSystem='latn']/currencyFormatLength"):
            if cfl.get("type") != "short":
                continue
            for pe in cfl.iter("pattern"):
                if pe.get("type") and pe.get("alt") is None:
                    lines.append(f"CC\t{tag}\t{pe.get('type')}\t{pe.get('count') or 'other'}\t{pe.text}")
                    got = True
        if got:
            break
    for r in roots:
        if r is None:
            continue
        ups = r.findall("numbers/currencyFormats[@numberSystem='latn']/unitPattern")
        if ups:
            for u in ups:
                if u.get("alt") is None:
                    lines.append(f"CU\t{tag}\t{u.get('count') or 'other'}\t{u.text}")
            break
    if tag not in FULL:
        continue
    # Currencies, field by field from root up.
    cur = {}
    for r in reversed(roots):
        if r is None:
            continue
        for c in r.findall("numbers/currencies/currency"):
            d = cur.setdefault(c.get("type"), {})
            for e in c:
                if e.get("draft") == "unconfirmed" or e.text is None:
                    continue
                if e.tag == "symbol":
                    d["narrow" if e.get("alt") == "narrow" else ("symbol" if e.get("alt") is None else None)] = e.text
                elif e.tag == "displayName":
                    d["name" if e.get("count") is None else "name-" + e.get("count")] = e.text
    for code in sorted(cur):
        for k, v in sorted(cur[code].items(), key=lambda x: str(x[0])):
            if k is not None:
                lines.append(f"CY\t{tag}\t{code}\t{k}\t{v}")
    # Units.
    for length in ["long", "short", "narrow"]:
        for r in roots:
            if r is None:
                continue
            ul = [x for x in r.findall("units/unitLength") if x.get("type") == length]
            if not ul:
                continue
            per = ul[0].find("compoundUnit[@type='per']/compoundUnitPattern")
            if per is not None:
                lines.append(f"PER\t{tag}\t{length}\t{per.text}")
                break
        done = set()
        for r in roots:
            if r is None:
                continue
            for ulx in r.findall("units/unitLength"):
                if ulx.get("type") != length:
                    continue
                for u in ulx.findall("unit"):
                    t = u.get("type")
                    name = t.split("-", 1)[1] if "-" in t else t
                    per_ok = "-per-" in name and all(x in UNITS for x in name.split("-per-"))
                    if (name not in UNITS and not per_ok) or name in done:
                        continue
                    if t.startswith("concentr-") and name != "percent":
                        continue
                    pats = [(p.get("count"), p.text) for p in u.findall("unitPattern") if p.get("case") is None and p.get("alt") is None]
                    if not pats:
                        continue
                    done.add(name)
                    for c, p in pats:
                        lines.append(f"U\t{tag}\t{name}\t{length}\tcount-{c}\t{p}")
                    pu = u.find("perUnitPattern")
                    if pu is not None:
                        lines.append(f"U\t{tag}\t{name}\t{length}\tper\t{pu.text}")
                    dn = u.find("displayName")
                    if dn is not None:
                        lines.append(f"U\t{tag}\t{name}\t{length}\tname\t{dn.text}")

text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
with open(OUT, "wb") as f:
    f.write(z)
print(f"{OUT}: {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
