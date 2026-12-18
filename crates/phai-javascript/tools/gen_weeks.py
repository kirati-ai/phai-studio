# Writes src/intl/data/weeks.txt: each region's week for Intl.Locale.prototype.getWeekInfo,
# from CLDR's common/supplemental/supplementalData.xml (weekData: firstDay, weekendStart,
# weekendEnd; the entries with an "alt" attribute are left out):
#
#   <region> <first day> <weekend start> <weekend end>     days 1 (Monday) to 7 (Sunday)
#
# "001" is the world's, for a region with no entry of its own.
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python tools/gen_weeks.py
import os
import sys
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "cldr", "49", "common", "supplemental", "supplementalData.xml")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "weeks.txt")
DAYS = {"mon": 1, "tue": 2, "wed": 3, "thu": 4, "fri": 5, "sat": 6, "sun": 7}

if not os.path.exists(SRC):
    sys.exit(f"missing {SRC}: see the top of this file for where it comes from")
week = ET.parse(SRC).getroot().find("weekData")
table = {"first": {}, "start": {}, "end": {}}
for tag, key in (("firstDay", "first"), ("weekendStart", "start"), ("weekendEnd", "end")):
    for e in week.findall(tag):
        if e.get("alt"):
            continue
        for r in e.get("territories").split():
            table[key][r] = DAYS[e.get("day")]
regions = sorted(set(table["first"]) | set(table["start"]) | set(table["end"]))
w = table
out = ["# Week data from CLDR 49 common/supplemental/supplementalData.xml (tools/gen_weeks.py);",
       "# Copyright (c) 1991-2026 Unicode, Inc., Unicode License V3 (LICENSES/Unicode-3.0.txt)."]
for r in regions:
    f = w["first"].get(r, w["first"]["001"])
    s = w["start"].get(r, w["start"]["001"])
    e = w["end"].get(r, w["end"]["001"])
    out.append(f"{r} {f} {s} {e}")
with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
    fh.write("\n".join(out) + "\n")
print(f"{OUT}: {len(regions)} regions")
