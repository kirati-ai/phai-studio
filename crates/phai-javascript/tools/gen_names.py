# Writes src/intl/data/names.z: CLDR's display names for Intl.DisplayNames, raw DEFLATE, for the
# locales of gen_dates.py (Thai and English first) and every locale of their chains to root:
#
#   T tag cid              a BCP 47 tag and its CLDR locale
#   P cid parent           the locale its names come from when it has none of its own
#   N cid key value        key  l:code[:short|:variant|:menu]  a language (en, en_US, zh_Hant)
#                               s:code[:short]  a script, r:code[:short|:variant]  a region,
#                               v:code  a variant, c:code  a calendar,
#                               y:code[:symbol|:narrow]  a currency,
#                               pat:locale / pat:sep / pat:keytype  the localeDisplayPattern
#
# A locale's lines are only what differs from its parent's names (merged up to root).
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python -I tools/gen_names.py
import os
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import gen_dates as gd  # the locale list, the chain to root and the XML cache

OUT = os.path.join(gd.HERE, "..", "src", "intl", "data", "names.z")
ALTS = {None: "", "short": ":short", "variant": ":variant", "menu": ":menu"}


def good(e):
    # scope="core" is a shorter name for menus inside a context (พุทธ beside ปฏิทินพุทธ): not used.
    return (
        e.get("draft") != "unconfirmed"
        and e.get("scope") is None
        and e.text is not None
        and "\t" not in e.text
        and "\n" not in e.text
    )


def own(cid):
    """The names a locale's own file gives."""
    r = gd.load(cid)
    out = {}
    if r is None:
        return out
    ldn = r.find("localeDisplayNames")
    if ldn is not None:
        for group, k in (("languages/language", "l"), ("scripts/script", "s"), ("territories/territory", "r"), ("variants/variant", "v")):
            for e in ldn.findall(group):
                if good(e) and e.get("alt") in ALTS:
                    out[f"{k}:{e.get('type')}{ALTS[e.get('alt')]}"] = e.text
        for e in ldn.findall("types/type"):
            if e.get("key") == "calendar" and good(e) and e.get("alt") is None:
                out[f"c:{e.get('type')}"] = e.text
        ldp = ldn.find("localeDisplayPattern")
        if ldp is not None:
            for tag, k in (("localePattern", "locale"), ("localeSeparator", "sep"), ("localeKeyTypePattern", "keytype")):
                e = ldp.find(tag)
                if e is not None and good(e):
                    out[f"pat:{k}"] = e.text
    for c in r.findall("numbers/currencies/currency"):
        code = c.get("type")
        for e in c:
            if not good(e):
                continue
            if e.tag == "displayName" and e.get("count") is None:
                out[f"y:{code}"] = e.text
            elif e.tag == "symbol" and e.get("alt") is None:
                out[f"y:{code}:symbol"] = e.text
            elif e.tag == "symbol" and e.get("alt") == "narrow":
                out[f"y:{code}:narrow"] = e.text
    return out


merged = {}


def names(cid):
    """A locale's names merged with its parents' up to root."""
    if cid not in merged:
        ch = gd.chain(cid)
        base = names(ch[1]) if len(ch) > 1 else {}
        m = dict(base)
        m.update(own(cid))
        merged[cid] = m
    return merged[cid]


lines = []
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
            lines.append(f"N\t{cid}\t{k}\t{mine[k]}")
text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
open(OUT, "wb").write(z)
print(f"{OUT}: {len(cids)} locales, {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
