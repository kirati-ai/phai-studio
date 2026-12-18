# Writes src/intl/data/collation.z: the CLDR root collation (UTS #10 with CLDR's changes, LDML
# part 5) for Intl.Collator and String.prototype.localeCompare, raw-DEFLATE compressed:
#
#   "E\t<code points>\t<collation elements>"  every explicit entry of allkeys_CLDR.txt (hex, a
#        contraction has several code points; an element is p.s.t, "*" before a variable one)
#   "I\t<first>\t<last>\t<base>"  the implicit-weight ranges (@implicitweights of allkeys.txt)
#   "U\t<first>\t<last>"  Unified_Ideograph (PropList.txt), for the Han implicit weights
#   "R\t<locale>\t<type>\t<rules>"  the tailorings this engine has (LDML collation rules, the
#        text of CLDR's collation/<locale>.xml with comments taken out, "\n" between lines)
#
# From CLDR's release https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (common/uca/
# allkeys_CLDR.txt, common/collation/*.xml; tools/cldr/49) and the UCD
# https://www.unicode.org/Public/17.0.0/ (uca/allkeys.txt, ucd/PropList.txt; tools/ucd/17.0.0).
# Taken 2026-12-17; not in git.
#
# Run: python tools/gen_collation.py
import os
import re
import sys
import zlib
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
CLDR = os.path.join(HERE, "cldr", "49", "common")
UCD = os.path.join(HERE, "ucd", "17.0.0")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "collation.z")

# The tailorings carried: (locale, CLDR type). Others fall back to the root order.
# Root's own types (eor, emoji) are written as "und": every locale has them.
TAILORINGS = [("th", "standard"), ("de", "phonebook"), ("de", "search"), ("root", "eor"), ("root", "emoji")]
BCP47_TYPE = {"phonebk": "phonebook", "trad": "traditional", "dict": "dictionary"}


def need(p):
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    return p


lines = []
CE = re.compile(r"\[([.*])([0-9A-F]{4})\.([0-9A-F]{4})\.([0-9A-F]{4})\]")
with open(need(os.path.join(CLDR, "uca", "allkeys_CLDR.txt")), encoding="utf-8") as f:
    for line in f:
        body = line.split("#", 1)[0].strip()
        if not body or body.startswith("@"):
            continue
        cps, ces = body.split(";", 1)
        cps = " ".join(f"{int(x, 16):X}" for x in cps.split())
        out = []
        for m in CE.finditer(ces):
            v = "*" if m.group(1) == "*" else ""
            out.append(f"{v}{int(m.group(2), 16):X}.{int(m.group(3), 16):X}.{int(m.group(4), 16):X}")
        lines.append(f"E\t{cps}\t{' '.join(out)}")

with open(need(os.path.join(UCD, "uca", "allkeys.txt")), encoding="utf-8") as f:
    for line in f:
        if line.startswith("@implicitweights"):
            body = line.split("#", 1)[0][len("@implicitweights"):].strip()
            rng, base = [x.strip() for x in body.split(";")]
            lo, hi = rng.split("..")
            lines.append(f"I\t{lo}\t{hi}\t{base}")

with open(need(os.path.join(UCD, "PropList.txt")), encoding="utf-8") as f:
    for line in f:
        body = line.split("#", 1)[0].strip()
        if not body:
            continue
        rng, prop = [x.strip() for x in body.split(";")]
        if prop != "Unified_Ideograph":
            continue
        r = rng.split("..")
        lines.append(f"U\t{r[0]}\t{r[-1]}")

def strip_comment(line):
    # "#" starts a comment outside quotes ('#⃣' in the emoji order is text).
    quoted = False
    for i, ch in enumerate(line):
        if ch == "'":
            quoted = not quoted
        elif ch == "#" and not quoted:
            return line[:i]
    return line


def rules_of(loc, typ, depth=0):
    root = ET.parse(need(os.path.join(CLDR, "collation", loc + ".xml"))).getroot()
    for c in root.iter("collation"):
        if c.get("type") != typ:
            continue
        cr = c.find("cr")
        rules = []
        for l in (cr.text or "").splitlines():
            l = strip_comment(l).strip()
            if not l:
                continue
            m = re.match(r"^\[import ([a-z]+)-u-co-([a-z]+)\]$", l)
            if m:
                # An import of the same language's other tailoring is inlined; root's search
                # rules (und-u-co-search) are not carried.
                iloc, ityp = m.group(1), BCP47_TYPE.get(m.group(2), m.group(2))
                if iloc != "und" and depth < 4:
                    rules.extend(rules_of(iloc, ityp, depth + 1))
                continue
            rules.append(l)
        return rules
    return []


for loc, typ in TAILORINGS:
    lines.append(f"R\t{'und' if loc == 'root' else loc}\t{typ}\t" + "\\n".join(rules_of(loc, typ)))

text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
os.makedirs(os.path.dirname(OUT), exist_ok=True)
with open(OUT, "wb") as f:
    f.write(z)
print(f"{OUT}: {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
