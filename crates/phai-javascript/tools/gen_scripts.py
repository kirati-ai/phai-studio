# Writes src/intl/data/scripts.txt: each script's writing direction for
# Intl.Locale.prototype.getTextInfo, from CLDR's common/properties/scriptMetadata.txt
# (field 6, RTL: YES or NO; scripts it marks UNKNOWN, as Zyyy, are left out, so their
# direction is undefined).
#
#   <script> R|L
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python tools/gen_scripts.py
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "cldr", "49", "common", "properties", "scriptMetadata.txt")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "scripts.txt")

if not os.path.exists(SRC):
    sys.exit(f"missing {SRC}: see the top of this file for where it comes from")
out = ["# Script direction from CLDR 49 common/properties/scriptMetadata.txt (tools/gen_scripts.py);",
       "# Copyright (c) 1991-2026 Unicode, Inc., Unicode License V3 (LICENSES/Unicode-3.0.txt)."]
for line in open(SRC, encoding="utf-8"):
    body = line.split("#", 1)[0].strip()
    if not body:
        continue
    f = [x.strip() for x in body.split(";")]
    if len(f) > 6 and f[6] in ("YES", "NO"):
        out.append(f"{f[0]} {'R' if f[6] == 'YES' else 'L'}")
with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
    fh.write("\n".join(out) + "\n")
print(f"{OUT}: {len(out) - 2} scripts")
