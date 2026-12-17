# Writes the locale data of phai-javascript's Intl (ECMA-402) from CLDR, compressed with raw
# DEFLATE (src/intl/inflate.rs reads it) into src/intl/data/*.z, each a text of lines
# "SECTION<TAB>field<TAB>field..." read once, when first needed (src/intl/data.rs):
#
#   locale.z   aliases for canonicalizing language tags (UTS #35 Annex C: languageAlias,
#              scriptAlias, territoryAlias, variantAlias, subdivisionAlias in
#              supplementalMetadata.xml; the -u- and -t- value aliases of bcp47/*.xml), the likely
#              subtags (likelySubtags.xml), the valid -u- keys and values, the lists of
#              Intl.supportedValuesOf.
#   plural.z   plural rules of every locale (plurals.xml, ordinals.xml) and plural ranges.
#
# Read from CLDR's own release: https://www.unicode.org/Public/cldr/49/cldr-common-49.zip,
# unpacked into tools/cldr/49/ (taken 2026-12-17; not in git).
#
# Run: python tools/gen_intl_data.py
import os
import re
import sys
import zlib
import xml.etree.ElementTree as ET

CLDR_VERSION = "49"
HERE = os.path.dirname(os.path.abspath(__file__))
CLDR = os.path.join(HERE, "cldr", CLDR_VERSION, "common")
OUT = os.path.join(HERE, "..", "src", "intl", "data")


def xml(rel):
    p = os.path.join(CLDR, rel)
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    return ET.parse(p).getroot()


def write(name, lines):
    text = "\n".join(lines).encode("utf-8")
    c = zlib.compressobj(9, zlib.DEFLATED, -15)
    z = c.compress(text) + c.flush()
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, name), "wb") as f:
        f.write(z)
    print(f"{name}: {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")


UVALUE = re.compile(r"^[0-9a-z]{3,8}(-[0-9a-z]{3,8})*$")

# ---------------------------------------------------------------- locale.z
lines = [f"VERSION\t{CLDR_VERSION}"]
meta = xml("supplemental/supplementalMetadata.xml")
for kind, tag in [("language", "LA"), ("script", "SA"), ("territory", "RA"), ("variant", "VA"), ("subdivision", "DA")]:
    for e in meta.iter(kind + "Alias"):
        lines.append(f"{tag}\t{e.get('type')}\t{e.get('replacement')}")

likely = xml("supplemental/likelySubtags.xml")
for e in likely.iter("likelySubtag"):
    lines.append(f"LS\t{e.get('from')}\t{e.get('to')}")

# -u- and -t- keys: valid values and aliases. Keys whose values are open (CODEPOINTS, REORDER_CODE,
# RG_KEY_VALUE, SUBDIVISION_CODE, PRIVATE_USE) are marked so.
for fn in sorted(os.listdir(os.path.join(CLDR, "bcp47"))):
    if not fn.endswith(".xml"):
        continue
    root = xml("bcp47/" + fn)
    for key in root.iter("key"):
        ext = key.get("extension", "u")
        k = key.get("name")
        lines.append(f"K{ext}\t{k}\t{key.get('alias') or ''}\t{'D' if key.get('deprecated') == 'true' else ''}")
        for t in key.iter("type"):
            n = t.get("name")
            lines.append(f"T{ext}\t{k}\t{n}\t{'D' if t.get('deprecated') == 'true' else ''}\t{t.get('preferred') or ''}")
            aliases = (t.get("alias") or "").split()
            if k == "tz" and aliases and t.get("deprecated") != "true":
                # The IANA name (the first alias is the canonical one) and the BCP 47 id.
                lines.append(f"TZ\t{n}\t{aliases[0]}\t{t.get('iana') or aliases[0]}\t{' '.join(aliases)}")
            for a in aliases:
                a = a.lower()
                if UVALUE.match(a) and a != n:
                    lines.append(f"TA{ext}\t{k}\t{a}\t{t.get('preferred') or n}")
            if t.get("deprecated") == "true" and t.get("preferred"):
                lines.append(f"TA{ext}\t{k}\t{n}\t{t.get('preferred')}")

# Regular currencies (ISO 4217) and units for supportedValuesOf.
val = xml("validity/currency.xml")
for e in val.iter("id"):
    if e.get("idStatus") == "regular":
        lines.append("CUR\t" + " ".join(e.text.split()))
ns = xml("supplemental/numberingSystems.xml")
for e in ns.iter("numberingSystem"):
    if e.get("type") == "numeric":
        lines.append(f"NS\t{e.get('id')}\t{e.get('digits')}")
# Currency digits (supplementalData.xml currencyData/fractions).
sd = xml("supplemental/supplementalData.xml")
for e in sd.iter("info"):
    if e.get("iso4217"):
        lines.append(f"CD\t{e.get('iso4217')}\t{e.get('digits')}\t{e.get('rounding')}")
write("locale.z", lines)

# ---------------------------------------------------------------- plural.z
lines = [f"VERSION\t{CLDR_VERSION}"]
for fn, kind in [("plurals.xml", "cardinal"), ("ordinals.xml", "ordinal")]:
    root = xml("supplemental/" + fn)
    for pr in root.iter("pluralRules"):
        locs = pr.get("locales").split()
        rules = []
        for r in pr.iter("pluralRule"):
            text = (r.text or "").split("@")[0].strip()
            rules.append(f"{r.get('count')}:{text}")
        for loc in locs:
            lines.append(f"P{kind[0]}\t{loc}\t" + "\t".join(rules))
root = xml("supplemental/pluralRanges.xml")
for prs in root.iter("pluralRanges"):
    for loc in prs.get("locales").split():
        for r in prs.iter("pluralRange"):
            lines.append(f"PR\t{loc}\t{r.get('start')}\t{r.get('end')}\t{r.get('result')}")
write("plural.z", lines)
