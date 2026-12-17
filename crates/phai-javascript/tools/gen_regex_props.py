# Writes src/regex_props_tables.rs: the sets of code points (and of strings) that `\p{...}` names in
# a regular expression (ECMA-262 22.2.2.9 UnicodeMatchProperty / UnicodeMatchPropertyValue, tables
# 67-69): General_Category, Script, Script_Extensions, the binary properties and, with the `v` flag,
# the binary properties of strings. Read from the Unicode Character Database files themselves:
#
#   https://www.unicode.org/Public/17.0.0/ucd/  DerivedCoreProperties.txt, PropList.txt, Scripts.txt,
#       ScriptExtensions.txt, PropertyAliases.txt, PropertyValueAliases.txt, DerivedNormalizationProps.txt,
#       extracted/DerivedGeneralCategory.txt, extracted/DerivedBinaryProperties.txt, emoji/emoji-data.txt
#   https://www.unicode.org/Public/17.0.0/emoji/  emoji-sequences.txt, emoji-zwj-sequences.txt
#
# all side by side in tools/ucd/17.0.0/ (taken 2026-12-16 and 2026-12-17; not in git). A newer Unicode: a new folder
# and VERSION below, as tools/gen_unicode.py.
#
# Run: python tools/gen_regex_props.py   (from anywhere), then cargo fmt is not needed (the file is
# skipped by rustfmt).
import os
import re
import sys

VERSION = "17.0.0"
HERE = os.path.dirname(os.path.abspath(__file__))
UCD = os.path.join(HERE, "ucd", VERSION)
OUT = os.path.join(HERE, "..", "src", "regex_props_tables.rs")
MAX = 0x10FFFF


def path(name):
    p = os.path.join(UCD, name)
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    return p


def lines(name):
    with open(path(name), encoding="utf-8") as f:
        for line in f:
            body = line.split("#", 1)[0].strip()
            if body:
                yield [p.strip() for p in body.split(";")]


def cps(code):
    a, _, b = code.partition("..")
    return int(a, 16), int(b or a, 16)


def merge(ranges):
    out = []
    for a, b in sorted(ranges):
        if out and a <= out[-1][1] + 1:
            out[-1] = (out[-1][0], max(out[-1][1], b))
        else:
            out.append((a, b))
    return out


def complement(ranges):
    out, nxt = [], 0
    for a, b in merge(ranges):
        if a > nxt:
            out.append((nxt, a - 1))
        nxt = b + 1
    if nxt <= MAX:
        out.append((nxt, MAX))
    return out


def read_props(name, wanted=None):
    out = {}
    for f in lines(name):
        if len(f) < 2 or " " in f[0].strip():
            continue
        prop = f[1]
        if wanted is not None and prop not in wanted:
            continue
        out.setdefault(prop, []).append(cps(f[0]))
    return {k: merge(v) for k, v in out.items()}


def main():
    # Aliases: property names and property values.
    prop_alias = {}
    for f in lines("PropertyAliases.txt"):
        for n in f:
            prop_alias[n] = f[1]
    gc_names, sc_names, gc_groups = {}, {}, {}
    with open(path("PropertyValueAliases.txt"), encoding="utf-8") as fh:
        for line in fh:
            body, _, comment = line.partition("#")
            f = [p.strip() for p in body.split(";")]
            if len(f) < 3:
                continue
            if f[0] == "gc":
                gc_names[f[1]] = f[1:]
                if comment.strip() and "|" in comment:
                    gc_groups[f[1]] = [p.strip() for p in comment.split("|")]
            elif f[0] == "sc":
                sc_names[f[1]] = f[1:]

    # General_Category.
    gc = read_props("DerivedGeneralCategory.txt")
    for g, parts in gc_groups.items():
        gc[g] = merge([r for p in parts for r in gc[p]])
    sets = {}  # key -> ranges
    names = {}  # (kind, name) -> key
    for short, all_names in gc_names.items():
        key = "gc_" + short
        sets[key] = gc[short]
        for n in all_names:
            names[("gc", n)] = key

    # Script and Script_Extensions.
    long_to_short = {v[1]: k for k, v in sc_names.items()}
    sc = {}
    for f in lines("Scripts.txt"):
        sc.setdefault(long_to_short[f[1]], []).append(cps(f[0]))
    sc = {k: merge(v) for k, v in sc.items()}
    sc["Zzzz"] = complement([r for v in sc.values() for r in v])
    scx_listed, scx_extra = [], {}
    for f in lines("ScriptExtensions.txt"):
        r = cps(f[0])
        scx_listed.append(r)
        for s in f[1].split():
            scx_extra.setdefault(s, []).append(r)
    listed = merge(scx_listed)
    for short, all_names in sc_names.items():
        base = sc.get(short, [])
        sets["sc_" + short] = base
        # scx: the script's own characters not listed in ScriptExtensions.txt, and those listed with it.
        not_listed = intersect(base, complement(listed))
        sets["scx_" + short] = merge(not_listed + scx_extra.get(short, []))
        for n in all_names:
            names[("sc", n)] = "sc_" + short
            names[("scx", n)] = "scx_" + short

    # Binary properties (table 67).
    binary = {
        "ASCII": [(0, 0x7F)],
        "Any": [(0, MAX)],
        "Assigned": complement(gc["Cn"]),
    }
    binary.update(read_props("PropList.txt"))
    binary.update(read_props("DerivedCoreProperties.txt"))
    binary.update(read_props("DerivedBinaryProperties.txt", {"Bidi_Mirrored"}))
    binary.update(read_props("DerivedNormalizationProps.txt", {"Changes_When_NFKC_Casefolded"}))
    binary.update(read_props("emoji-data.txt"))
    wanted_binary = [
        "ASCII", "ASCII_Hex_Digit", "Alphabetic", "Any", "Assigned", "Bidi_Control", "Bidi_Mirrored",
        "Case_Ignorable", "Cased", "Changes_When_Casefolded", "Changes_When_Casemapped",
        "Changes_When_Lowercased", "Changes_When_NFKC_Casefolded", "Changes_When_Titlecased",
        "Changes_When_Uppercased", "Dash", "Default_Ignorable_Code_Point", "Deprecated", "Diacritic",
        "Emoji", "Emoji_Component", "Emoji_Modifier", "Emoji_Modifier_Base", "Emoji_Presentation",
        "Extended_Pictographic", "Extender", "Grapheme_Base", "Grapheme_Extend", "Hex_Digit",
        "IDS_Binary_Operator", "IDS_Trinary_Operator", "ID_Continue", "ID_Start", "Ideographic",
        "Join_Control", "Logical_Order_Exception", "Lowercase", "Math", "Noncharacter_Code_Point",
        "Pattern_Syntax", "Pattern_White_Space", "Quotation_Mark", "Radical", "Regional_Indicator",
        "Sentence_Terminal", "Soft_Dotted", "Terminal_Punctuation", "Unified_Ideograph", "Uppercase",
        "Variation_Selector", "White_Space", "XID_Continue", "XID_Start",
    ]
    for b in wanted_binary:
        if b not in binary:
            sys.exit(f"binary property {b} not found in the files")
        key = "bin_" + b
        sets[key] = binary[b]
        names[("bin", b)] = key
        for alias, canonical in prop_alias.items():
            if canonical == b:
                names[("bin", alias)] = key

    # Binary properties of strings (table 69).
    seq_chars, seq_strings = {}, {}
    for name in ("emoji-sequences.txt", "emoji-zwj-sequences.txt"):
        for f in lines(name):
            prop, code = f[1], f[0]
            if " " in code:
                seq_strings.setdefault(prop, []).append([int(c, 16) for c in code.split()])
            else:
                seq_chars.setdefault(prop, []).append(cps(code))
    of_strings = [
        "Basic_Emoji", "Emoji_Keycap_Sequence", "RGI_Emoji_Modifier_Sequence", "RGI_Emoji_Flag_Sequence",
        "RGI_Emoji_Tag_Sequence", "RGI_Emoji_ZWJ_Sequence",
    ]
    for p in of_strings:
        if p not in seq_chars and p not in seq_strings:
            sys.exit(f"property of strings {p} not found")
    seq_chars["RGI_Emoji"] = [r for p in of_strings for r in seq_chars.get(p, [])]
    seq_strings["RGI_Emoji"] = [s for p in of_strings for s in seq_strings.get(p, [])]

    # Write: each set once, then the names.
    out = [
        f"// Generated by tools/gen_regex_props.py from the Unicode Character Database {VERSION}.",
        "// Do not edit by hand. Each set is [start, end, start, end, ...], sorted, merged.",
        "#![cfg_attr(rustfmt, rustfmt_skip)]",
        "",
    ]
    idents = {}
    for i, key in enumerate(sorted(sets)):
        ident = f"S{i}"
        idents[key] = ident
        flat = [x for r in merge(sets[key]) for x in r]
        out.append(f"// {key}")
        out.append(f"static {ident}: &[u32] = &[{','.join(hex_(x) for x in flat)}];")
    for kind, title in [("gc", "GENERAL_CATEGORY"), ("sc", "SCRIPT"), ("scx", "SCRIPT_EXTENSIONS"), ("bin", "BINARY")]:
        entries = sorted((n, idents[k]) for (kd, n), k in names.items() if kd == kind)
        out.append(f"pub(crate) static {title}: &[(&str, &[u32])] = &[")
        out.extend(f'    ("{n}", {ident}),' for n, ident in entries)
        out.append("];")
    out.append("pub(crate) static OF_STRINGS: &[(&str, &[u32], &[&[u32]])] = &[")
    for p in of_strings + ["RGI_Emoji"]:
        flat = [x for r in merge(seq_chars.get(p, [])) for x in r]
        strs = ",".join("&[" + ",".join(hex_(c) for c in s) + "]" for s in seq_strings.get(p, []))
        out.append(f'    ("{p}", &[{",".join(hex_(x) for x in flat)}], &[{strs}]),')
    out.append("];")
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(out) + "\n")
    print(f"wrote {OUT}: {len(sets)} sets, {sum(len(v) for v in sets.values())} ranges")


def hex_(x):
    return f"0x{x:X}"


def intersect(a, b):
    out, i, j = [], 0, 0
    a, b = merge(a), merge(b)
    while i < len(a) and j < len(b):
        lo, hi = max(a[i][0], b[j][0]), min(a[i][1], b[j][1])
        if lo <= hi:
            out.append((lo, hi))
        if a[i][1] < b[j][1]:
            i += 1
        else:
            j += 1
    return out


if __name__ == "__main__":
    main()
