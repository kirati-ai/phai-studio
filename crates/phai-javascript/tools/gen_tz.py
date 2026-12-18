# Writes src/intl/data/zones.z: the IANA time zone database compiled to offsets, raw DEFLATE.
#
#   Z name initial transitions tail_from tail
#       initial      offset from UTC in seconds before the first transition
#       transitions  "dt,offset[,d] ..." dt in seconds from the previous transition (the first from
#                    1970-01-01T00:00Z), offset the total UTC offset in seconds from then on, d when
#                    it is daylight (summer) time: a save above zero, or, in a zone whose rules save
#                    below zero in winter (Europe/Dublin, Africa/Casablanca), a save of zero
#       tail_from    from this UTC second on, the offset comes from the tail's rules (or none)
#       tail         "std|month,kind,day,dow,at,atkind,save|..." the zone's rules that go on
#                    for ever (TO max): kind 0 a day of the month, 1 the last dow, 2 dow>=day,
#                    3 dow<=day; dow 0 Sunday; atkind w (wall), s (standard), u (UTC)
#   L link target
#
# zic's way, done here: each era of a zone (STDOFF RULES UNTIL), the rules' transitions in UTC,
# wall times read with the save in effect before them, UNTIL with the save in effect at it.
# Only the total offset is kept (what Intl.DateTimeFormat needs); abbreviations are not.
# backzone's zones replace the main files' links of the same name (their own history before 1970)
# where zone.tab lists them (PACKRATLIST=zone.tab).
#
# From https://data.iana.org/time-zones/releases/tzdata2025b.tar.gz (public domain),
# fetched by tools/get_tzdata.sh into tools/tzdata/2025b (not in git). A newer release:
# sh tools/get_tzdata.sh 2026a, then python -I tools/gen_tz.py tools/tzdata/2026a
import os
import sys
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "src", "intl", "data", "zones.z")
SRC = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "tzdata", "2025b")
FILES = ["africa", "antarctica", "asia", "australasia", "europe", "northamerica", "southamerica", "etcetera", "backward"]
MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
DAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"]
MAXY = 10**6


def days_from_civil(y, m, d):
    y -= m <= 2
    era = (y if y >= 0 else y - 399) // 400
    yoe = y - era * 400
    doy = (153 * (m + (-3 if m > 2 else 9)) + 2) // 5 + d - 1
    doe = yoe * 365 + yoe // 4 - yoe // 100 + doy
    return era * 146097 + doe - 719468


def month_len(y, m):
    if m == 2:
        return 29 if (y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)) else 28
    return [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m - 1]


def month(s):
    s = s.lower()[:3]
    if s in MONTHS:
        return MONTHS.index(s) + 1
    sys.exit(f"month {s!r}")


def dow(s):
    s = s.lower()
    for i, n in enumerate(DAYS):
        if s.startswith(n):
            return i
    sys.exit(f"weekday {s!r}")


def dayspec(s):
    """(kind, day, dow): 0 a day, 1 last dow, 2 dow>=day, 3 dow<=day."""
    if s.lower().startswith("last"):
        return (1, 0, dow(s[4:]))
    for op, k in ((">=", 2), ("<=", 3)):
        if op in s:
            a, b = s.split(op)
            return (k, int(b), dow(a))
    return (0, int(s), 0)


def day_of(y, m, spec):
    kind, d, w = spec
    if kind == 0:
        return days_from_civil(y, m, d)
    if kind == 1:
        last = days_from_civil(y, m, month_len(y, m))
        return last - ((last + 4 - w) % 7)  # 1970-01-01 was a Thursday (4)
    if kind == 2:
        first = days_from_civil(y, m, d)
        return first + ((w - (first + 4)) % 7)
    first = days_from_civil(y, m, d)
    return first - (((first + 4) - w) % 7)


def hms(s):
    """Seconds and the suffix letter (w, s or u) of h[:mm[:ss]][wsugzd]."""
    if s == "-":
        return 0, "w"
    kind = "w"
    if s[-1].isalpha():
        kind = s[-1].lower()
        s = s[:-1]
        kind = {"g": "u", "z": "u", "d": "w"}.get(kind, kind)
    neg = s.startswith("-")
    if neg:
        s = s[1:]
    parts = s.split(":")
    v = int(parts[0]) * 3600
    if len(parts) > 1:
        v += int(parts[1]) * 60
    if len(parts) > 2:
        sec = parts[2]
        v += int(sec.split(".")[0])
    return (-v if neg else v), kind


def read(path):
    rules, zones, links = {}, {}, {}
    cur = None
    for raw in open(path, encoding="utf-8"):
        # backzone's links for a PACKRATLIST=zone.tab build (Africa/Timbuktu is Africa/Bamako).
        if raw.startswith("#PACKRATLIST zone.tab Link"):
            f = raw.split()
            links[f[4]] = f[3]
            continue
        line = raw.split("#", 1)[0].rstrip()
        if not line.strip():
            continue
        f = line.split()
        if line[0] not in " \t":
            cur = None
        if f[0] == "Rule":
            _, name, fr, to, _typ, inm, on, at, save, _letter = f[:10]
            fy = -MAXY if fr == "min" else int(fr)
            ty = fy if to == "only" else (MAXY if to == "max" else int(to))
            a, ak = hms(at)
            sv, _ = hms(save)
            rules.setdefault(name, []).append((fy, ty, month(inm), dayspec(on), a, ak, sv))
        elif f[0] == "Zone":
            cur = f[1]
            zones[cur] = [era(f[2:])]
        elif f[0] == "Link":
            links[f[2]] = f[1]
        elif cur is not None:
            zones[cur].append(era(f))
        else:
            sys.exit(f"{path}: {line!r}")
    return rules, zones, links


def era(f):
    std, _ = hms(f[0])
    r = f[1]
    if r == "-":
        rule = ("fixed", 0)
    elif r[0].isdigit() or r[0] == "-":
        rule = ("fixed", hms(r)[0])
    else:
        rule = ("named", r)
    until = None
    if len(f) > 3:
        u = f[3:]
        y = int(u[0])
        m = month(u[1]) if len(u) > 1 else 1
        d = dayspec(u[2]) if len(u) > 2 else (0, 1, 0)
        t, k = hms(u[3]) if len(u) > 3 else (0, "w")
        until = (day_of(y, m, d) * 86400 + t, k, y)
    return (std, rule, until)


def to_utc(local, kind, std, save):
    if kind == "u":
        return local
    if kind == "s":
        return local - std
    return local - std - save


def events(rs, std, ylo, yhi):
    """The rules' transitions of the years ylo..yhi, in order, as (utc, save), wall times read
    with the save in effect before each."""
    ev = []
    for fy, ty, m, spec, at, ak, sv in rs:
        for y in range(max(fy, ylo), min(ty, yhi) + 1):
            local = day_of(y, m, spec) * 86400 + at
            ev.append((local + (std if ak == "u" else 0), local, ak, sv))
    ev.sort(key=lambda e: e[0])
    out, prev = [], 0
    for _, local, ak, sv in ev:
        out.append((to_utc(local, ak, std, prev), sv))
        prev = sv
    return out


def year_of(t):
    """The UTC year of a time in seconds."""
    d = t // 86400
    lo, hi = -MAXY, MAXY
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if days_from_civil(mid, 1, 1) <= d:
            lo = mid
        else:
            hi = mid - 1
    return lo


def compile_zone(name, eras, rules):
    trans = []  # (utc, offset)
    initial = None
    start = None  # UTC start of the era, None before the first
    tail = None
    tail_from = None

    def add(t, off, dst=False):
        nonlocal initial
        off = (off, dst)
        if t is None:
            initial = off
            return
        if trans and t <= trans[-1][0]:
            trans[-1] = (t, off)
            if len(trans) > 1 and trans[-2][1] == off:
                trans.pop()
            elif len(trans) == 1 and initial == off:
                trans.pop()
            return
        last = trans[-1][1] if trans else initial
        if last != off:
            trans.append((t, off))

    for i, (std, rule, until) in enumerate(eras):
        final = until is None
        if rule[0] == "fixed":
            save = rule[1]
            add(start, std + save, save > 0)
            if not final:
                start = to_utc(until[0], until[1], std, save)
            continue
        rs = rules[rule[1]]
        negative = any(r[6] < 0 for r in rs)

        def dst(sv):
            return sv > 0 or (negative and sv == 0)

        if start is not None:
            ylo = year_of(start) - 1
        else:
            ylo = min([r[0] for r in rs if r[0] > -MAXY] + [1800])
        if final:
            forever = [r for r in rs if r[1] == MAXY]
            ystab = max([ylo + 1] + [r[0] for r in forever] + [r[1] for r in rs if r[1] != MAXY]) + 1
            yhi = ystab
        else:
            yhi = until[2] + 1
        ev = events(rs, std, ylo, yhi)
        save = 0
        k = 0
        if start is not None:
            while k < len(ev) and ev[k][0] <= start:
                save = ev[k][1]
                k += 1
        add(start, std + save, dst(save))
        end = None
        while k < len(ev):
            t, sv = ev[k]
            if not final:
                end = to_utc(until[0], until[1], std, save)
                if t >= end:
                    break
            add(t, std + sv, dst(sv))
            save = sv
            k += 1
        if not final:
            start = to_utc(until[0], until[1], std, save)
        else:
            tail_from = days_from_civil(yhi + 1, 1, 1) * 86400
            forever = [r for r in rs if r[1] == MAXY]
            if forever:
                tail = (std, forever)
    if initial is None:
        sys.exit(f"{name}: no initial offset")
    return initial[0], trans, tail_from, tail


def main():
    rules, zones, links = {}, {}, {}
    for f in FILES:
        r, z, l = read(os.path.join(SRC, f))
        rules.update(r)
        zones.update(z)
        links.update(l)
    br, bz, bl = read(os.path.join(SRC, "backzone"))
    for k, v in br.items():
        rules.setdefault(k, v)
    # As zic's PACKRATDATA=backzone PACKRATLIST=zone.tab, which ECMA-402 asks for: backzone's
    # history only for the zones zone.tab lists, so other links stay links (Asia/Chongqing is
    # Asia/Shanghai, Atlantic/Jan_Mayen is Europe/Berlin).
    tab = set()
    for line in open(os.path.join(SRC, "zone.tab"), encoding="utf-8"):
        if line.strip() and not line.startswith("#"):
            tab.add(line.split("\t")[2].strip())
    for name, eras in bz.items():
        if name in links and name in tab:  # a zone of its own before 1970, a link in the main files
            del links[name]
            zones[name] = eras
    # backzone's links win over the main files' (Africa/Asmera follows Africa/Asmara, not Nairobi).
    for name, target in bl.items():
        if name not in zones:
            links[name] = target
    version = open(os.path.join(SRC, "version"), encoding="ascii").read().strip()
    lines = [f"V\t{version}"]
    for name in sorted(zones):
        initial, trans, tail_from, tail = compile_zone(name, zones[name], rules)
        prev = 0
        parts = []
        for t, (off, dst) in trans:
            parts.append(f"{t - prev},{off}" + (",d" if dst else ""))
            prev = t
        ts = ""
        if tail:
            std, rs = tail
            ts = str(std) + "".join(
                f"|{m},{spec[0]},{spec[1]},{spec[2]},{at},{ak},{sv}" for _fy, _ty, m, spec, at, ak, sv in rs
            )
        lines.append(f"Z\t{name}\t{initial}\t{' '.join(parts)}\t{tail_from if tail else ''}\t{ts}")
    for name in sorted(links):
        t = links[name]
        while t in links:
            t = links[t]
        if t not in zones:
            sys.exit(f"link {name} -> {t}: no such zone")
        lines.append(f"L\t{name}\t{t}")
    text = "\n".join(lines).encode("utf-8")
    c = zlib.compressobj(9, zlib.DEFLATED, -15)
    z = c.compress(text) + c.flush()
    open(OUT, "wb").write(z)
    nz = len(zones)
    nt = sum(len(l.split("\t")[3].split()) for l in lines if l.startswith("Z"))
    print(f"{OUT}: tzdata {version}, {nz} zones, {len(links)} links, {nt} transitions, {len(text)} bytes, {len(z)} compressed")


main()
