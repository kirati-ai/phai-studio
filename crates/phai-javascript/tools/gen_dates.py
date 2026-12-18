# Writes src/intl/data/dates.z: what Intl.DateTimeFormat needs of each locale it formats for,
# from CLDR's main/*.xml (the locale's chain to root, as gen_numbers.py walks it) and
# supplemental data, raw DEFLATE. Calendars gregorian, buddhist, chinese, dangi, coptic,
# ethiopic, hebrew, indian, islamic, japanese, persian and roc; each group of a calendar comes
# from where root.xml's aliases send it when the locale has none of its own (buddhist's months
# from gregorian, its date formats from "generic").
#
#   MO loc cal ctx width n text        month n (1-13; hebrew 14 is month 7 of a leap year, Adar II),
#                                      ctx format|stand-alone
#   MP loc cal ctx width text          monthPatterns' leap pattern ({0}bis), ctx also numeric
#   CY loc cal n text                  cyclic year names (abbreviated, format), n 1-60
#   AS loc cal kind other              a calendar's lines of one kind (MO, DF, AF...) are the
#                                      same as another calendar's of the locale (written once)
#   DA loc cal ctx width day text      sun..sat
#   ER loc cal width n text            eraAbbr|eraNames|eraNarrow (japanese: 0 bce, 1 ce from
#                                      gregorian, 2-6 meiji, taisho, showa, heisei, reiwa)
#   DP loc cal ctx width type text     dayPeriods (am, pm, midnight, noon, morning1...)
#   DF loc cal date|time|dt|dtAt length pattern
#   AF loc cal id pattern              availableFormats
#   IF loc cal id diff pattern         intervalFormats; IFB loc cal fallback
#   TZ loc key value                   hourFormat, gmtFormat, gmtZeroFormat, utcLong, utcShort
#   DPR lang type at|from|before time  dayPeriodRules (supplemental)
#   HC region preferred allowed        timeData
#   CAL region calendars               calendarPreferenceData
#
# From https://www.unicode.org/Public/cldr/49/cldr-common-49.zip (tools/cldr/49; not in git).
# Run: python tools/gen_dates.py
import os
import sys
import zlib
import xml.etree.ElementTree as ET

HERE = os.path.dirname(os.path.abspath(__file__))
CLDR = os.path.join(HERE, "cldr", "49", "common")
OUT = os.path.join(HERE, "..", "src", "intl", "data", "dates.z")

LOCALES = {
    "en": "en", "en-US": "en_US", "en-GB": "en_GB", "en-IN": "en_IN",
    "th": "th", "th-TH": "th_TH",
    "de": "de", "de-DE": "de_DE", "ja": "ja", "ja-JP": "ja_JP", "ko": "ko", "ko-KR": "ko_KR",
    "zh": "zh", "zh-TW": "zh_Hant_TW", "zh-Hant-TW": "zh_Hant_TW", "zh-Hant": "zh_Hant",
    "pt": "pt", "pt-PT": "pt_PT",
    "ar": "ar",
}
CALS = {"gregorian": "gregory", "buddhist": "buddhist", "chinese": "chinese", "dangi": "dangi",
        "coptic": "coptic", "ethiopic": "ethiopic", "hebrew": "hebrew", "indian": "indian",
        "islamic": "islamic", "japanese": "japanese", "persian": "persian", "roc": "roc"}
MONTHS = {"coptic": 13, "ethiopic": 13, "hebrew": 14}


def need(p):
    if not os.path.exists(p):
        sys.exit(f"missing {p}: see the top of this file for where it comes from")
    return p


sd = ET.parse(need(os.path.join(CLDR, "supplemental", "supplementalData.xml"))).getroot()
parents = {}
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


def ok(e):
    return e.get("draft") != "unconfirmed" and e.get("alt") is None and e.text is not None


def calendar(root, cal):
    if root is None:
        return None
    for c in root.findall("dates/calendars/calendar"):
        if c.get("type") == cal:
            return c
    return None


# Which calendars an item group is looked up in, in order: the calendar, then where root.xml's
# alias for that group points, and on.
def cal_order(cal, group):
    out = [cal]
    root = load("root")
    while True:
        ce = calendar(root, out[-1])
        g = ce.find(group) if ce is not None else None
        a = g.find("alias") if g is not None else None
        if a is None or "'" not in a.get("path", ""):
            return out
        nxt = a.get("path").split("'")[1]
        if nxt in out:
            return out
        out.append(nxt)


def find_all(roots, cal, group, path):
    """The elements at path below the group of the first calendar/locale that has any."""
    for c in cal_order(cal, group):
        for r in roots:
            ce = calendar(r, c)
            if ce is None:
                continue
            els = [e for e in ce.findall(group + "/" + path) if ok(e)]
            if els:
                return els
    return []


def leaf(roots, cal, group, path, attr_pred):
    for c in cal_order(cal, group):
        for r in roots:
            ce = calendar(r, c)
            if ce is None:
                continue
            for e in ce.findall(group + "/" + path):
                if ok(e) and attr_pred(e):
                    return e.text
    return None


lines = []
for tag, cid in LOCALES.items():
    roots = [load(c) for c in chain(cid)]
    for cal in CALS:
        cn = CALS[cal]
        # Months and days with CLDR's fallbacks: stand-alone -> format, narrow/short -> abbreviated -> wide.
        widths = {"wide": ["wide"], "abbreviated": ["abbreviated", "wide"], "narrow": ["narrow", "abbreviated"],
                  "short": ["short", "abbreviated", "wide"]}
        for ctx in ["format", "stand-alone"]:
            for w in ["wide", "abbreviated", "narrow"]:
                for n in range(1, MONTHS.get(cal, 12) + 1):
                    v = None
                    # Hebrew's month 7 has a name of its own in a leap year (yeartype="leap").
                    t, yt = ("7", "leap") if n == 14 else (str(n), None)
                    for c2 in ([ctx, "format"] if ctx == "stand-alone" else ["format"]):
                        for w2 in widths[w]:
                            v = leaf(roots, cal, "months", f"monthContext[@type='{c2}']/monthWidth[@type='{w2}']/month",
                                     lambda e, t=t, yt=yt: e.get("type") == t and e.get("yeartype") == yt)
                            if v:
                                break
                        if v:
                            break
                    if v:
                        lines.append(f"MO\t{tag}\t{cn}\t{ctx}\t{w}\t{n}\t{v}")
            for w in ["wide", "abbreviated", "short", "narrow"]:
                for d in ["sun", "mon", "tue", "wed", "thu", "fri", "sat"]:
                    v = None
                    for c2 in ([ctx, "format"] if ctx == "stand-alone" else ["format"]):
                        for w2 in widths[w]:
                            v = leaf(roots, cal, "days", f"dayContext[@type='{c2}']/dayWidth[@type='{w2}']/day",
                                     lambda e, d=d: e.get("type") == d)
                            if v:
                                break
                        if v:
                            break
                    if v:
                        lines.append(f"DA\t{tag}\t{cn}\t{ctx}\t{w}\t{d}\t{v}")
            for w in ["wide", "abbreviated", "narrow"]:
                seen = set()
                for c2 in ([ctx, "format"] if ctx == "stand-alone" else ["format"]):
                    for w2 in widths[w]:
                        for e in find_all(roots, cal, "dayPeriods", f"dayPeriodContext[@type='{c2}']/dayPeriodWidth[@type='{w2}']/dayPeriod"):
                            t = e.get("type")
                            if t not in seen:
                                seen.add(t)
                                lines.append(f"DP\t{tag}\t{cn}\t{ctx}\t{w}\t{t}\t{e.text}")
        # Leap months (chinese, dangi) and cyclic year names.
        for ctx in ["format", "stand-alone", "numeric"]:
            for w in ["wide", "abbreviated", "narrow", "all"]:
                v = leaf(roots, cal, "monthPatterns",
                         f"monthPatternContext[@type='{ctx}']/monthPatternWidth[@type='{w}']/monthPattern",
                         lambda e: e.get("type") == "leap")
                if v:
                    lines.append(f"MP\t{tag}\t{cn}\t{ctx}\t{w}\t{v}")
        for e in find_all(roots, cal, "cyclicNameSets",
                          "cyclicNameSet[@type='years']/cyclicNameContext[@type='format']/cyclicNameWidth[@type='abbreviated']/cyclicName"):
            lines.append(f"CY\t{tag}\t{cn}\t{e.get('type')}\t{e.text}")
        root_eras = calendar(load("root"), cal_order(cal, "eras")[-1])
        types = sorted({e.get("type") for e in root_eras.findall("eras/eraAbbr/era")}, key=int) if root_eras is not None else []
        if cal == "japanese":
            types = [("0", "0", "gregorian"), ("1", "1", "gregorian")] + [(str(232 + i), str(2 + i), cal) for i in range(5)]
        else:
            types = [(t, t, cal) for t in types]
        for w in ["eraAbbr", "eraNames", "eraNarrow"]:
            for n, out_n, c3 in types:
                v = None
                for w2 in {"eraAbbr": ["eraAbbr"], "eraNames": ["eraNames", "eraAbbr"], "eraNarrow": ["eraNarrow", "eraAbbr"]}[w]:
                    v = leaf(roots, c3, "eras", f"{w2}/era", lambda e, n=n: e.get("type") == n)
                    if v:
                        break
                if v:
                    lines.append(f"ER\t{tag}\t{cn}\t{w}\t{out_n}\t{v}")
        for length in ["full", "long", "medium", "short"]:
            v = leaf(roots, cal, "dateFormats", f"dateFormatLength[@type='{length}']/dateFormat/pattern", lambda e: True)
            if v:
                lines.append(f"DF\t{tag}\t{cn}\tdate\t{length}\t{v}")
            v = leaf(roots, cal, "timeFormats", f"timeFormatLength[@type='{length}']/timeFormat/pattern", lambda e: True)
            if v:
                lines.append(f"DF\t{tag}\t{cn}\ttime\t{length}\t{v}")
            for kind, typ in [("dt", None), ("dtAt", "atTime")]:
                v = None
                for c in cal_order(cal, "dateTimeFormats"):
                    for r in roots:
                        ce = calendar(r, c)
                        if ce is None:
                            continue
                        for dl in ce.findall(f"dateTimeFormats/dateTimeFormatLength[@type='{length}']/dateTimeFormat"):
                            if dl.get("type") == typ:
                                p = dl.find("pattern")
                                if p is not None and ok(p):
                                    v = p.text
                                    break
                        if v:
                            break
                    if v:
                        break
                if v:
                    lines.append(f"DF\t{tag}\t{cn}\t{kind}\t{length}\t{v}")
        got = set()
        for c in cal_order(cal, "dateTimeFormats"):
            for r in roots:
                ce = calendar(r, c)
                if ce is None:
                    continue
                for it in ce.findall("dateTimeFormats/availableFormats/dateFormatItem"):
                    i = it.get("id")
                    if i in got or not ok(it) or it.get("count") not in (None, "other"):
                        continue
                    got.add(i)
                    lines.append(f"AF\t{tag}\t{cn}\t{i}\t{it.text}")
        got = set()
        fb = None
        for c in cal_order(cal, "dateTimeFormats"):
            for r in roots:
                ce = calendar(r, c)
                if ce is None:
                    continue
                f = ce.find("dateTimeFormats/intervalFormats/intervalFormatFallback")
                if fb is None and f is not None and ok(f):
                    fb = f.text
                for it in ce.findall("dateTimeFormats/intervalFormats/intervalFormatItem"):
                    for g in it.findall("greatestDifference"):
                        k = (it.get("id"), g.get("id"))
                        if k in got or not ok(g):
                            continue
                        got.add(k)
                        lines.append(f"IF\t{tag}\t{cn}\t{k[0]}\t{k[1]}\t{g.text}")
        if fb:
            lines.append(f"IFB\t{tag}\t{cn}\t{fb}")
    # Time zone formats.
    def tzleaf(path):
        for r in roots:
            if r is None:
                continue
            for e in r.findall("dates/timeZoneNames/" + path):
                if ok(e):
                    return e.text
        return None
    for key, path in [("hourFormat", "hourFormat"), ("gmtFormat", "gmtFormat"), ("gmtZeroFormat", "gmtZeroFormat"),
                      ("utcLong", "zone[@type='Etc/UTC']/long/standard"), ("utcShort", "zone[@type='Etc/UTC']/short/standard"),
                      ("gmtLong", "metazone[@type='GMT']/long/standard")]:
        v = tzleaf(path)
        if v:
            lines.append(f"TZ\t{tag}\t{key}\t{v}")

dpr = ET.parse(need(os.path.join(CLDR, "supplemental", "dayPeriods.xml"))).getroot()
for rs in dpr.iter("dayPeriodRuleSet"):
    if rs.get("type"):
        continue
    for rules in rs.findall("dayPeriodRules"):
        for lang in rules.get("locales").split():
            for r in rules.findall("dayPeriodRule"):
                for k in ["at", "from", "before"]:
                    if r.get(k):
                        lines.append(f"DPR\t{lang}\t{r.get('type')}\t{k}\t{r.get(k)}")
for h in sd.iter("hours"):
    for reg in h.get("regions").split():
        lines.append(f"HC\t{reg}\t{h.get('preferred')}\t{h.get('allowed')}")
for cp in sd.iter("calendarPreference"):
    for reg in cp.get("territories").split():
        lines.append(f"CAL\t{reg}\t{cp.get('ordering')}")

# A calendar whose lines of one kind repeat another calendar's (most take gregorian's days
# and generic's formats) says so in one AS line.
CAL_KINDS = {"MO", "DA", "DP", "ER", "DF", "AF", "IF", "IFB", "MP", "CY"}
groups = {}
order = []
rest = []
for ln in lines:
    f = ln.split("\t")
    if f[0] in CAL_KINDS:
        k = (f[1], f[2], f[0])
        if k not in groups:
            groups[k] = []
            order.append(k)
        groups[k].append("\t".join(f[3:]))
    else:
        rest.append(ln)
lines = []
seen = {}
for k in order:
    loc, cal, kind = k
    body = tuple(groups[k])
    first = seen.setdefault((loc, kind, body), cal)
    if first != cal:
        lines.append(f"AS\t{loc}\t{cal}\t{kind}\t{first}")
    else:
        lines.extend(f"{kind}\t{loc}\t{cal}\t{b}" for b in body)
lines.extend(rest)

text = "\n".join(lines).encode("utf-8")
c = zlib.compressobj(9, zlib.DEFLATED, -15)
z = c.compress(text) + c.flush()
with open(OUT, "wb") as f:
    f.write(z)
print(f"{OUT}: {len(lines)} lines, {len(text)} bytes, {len(z)} compressed")
