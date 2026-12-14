#!/usr/bin/env python3
"""Check phai-layout's test layouts against Chrome (docs/chrome-check.md).

1. Dump the tests' layouts (tests/common/html.rs writes one JSON per layout):
       set CARGO_TARGET_DIR=%TEMP%\\phai-layout-check-target
       set PHAI_LAYOUT_DUMP=%TEMP%\\phai-layout-dump
       cargo test --offline
2. Run this:  python tools/chrome-check.py %TEMP%\\phai-layout-dump [report.md]

Each layout becomes an iframe (srcdoc, the layout's viewport size) in a page of many; headless Chrome
loads the page, a script measures every `[data-n]` element's border box from its iframe's viewport
(getBoundingClientRect), and --dump-dom hands the numbers back. Each box's x, y, width and height is
compared with the engine's (tolerance 0.02 px: app units are 1/60 px, Chrome's 1/64). The report
(default: report.md in the dump folder) lists per test file the layouts that match and those that
differ, with every differing box; results.json beside it has everything.

Standard library only. Chrome runs headless with a throwaway profile under %TEMP%.
"""
import html
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from collections import defaultdict

CHROME_CANDIDATES = [
    os.path.join(os.environ.get(v, ""), "Google", "Chrome", "Application", "chrome.exe")
    for v in ("ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA")
]
# Ahem (the W3C test font, in Servo's WPT copy): ascent 0.8 em, descent 0.2 em, as the
# engine's SimpleShaper; the pages name it (tests/common/html.rs).
AHEM = os.environ.get("PHAI_AHEM", r"D:\Project.Rust\phai-browser\servo\tests\wpt\tests\fonts\Ahem.ttf")
FONT_FACE = '@font-face{font-family:Ahem;src:url("Ahem.ttf")}'
TOLERANCE = 0.02
PER_PAGE = 120
MAX_LISTED = 12

PAGE = """<!DOCTYPE html><html><head><meta charset="utf-8">
<style>body{margin:0} iframe{display:block;border:0;margin:0 0 4px 0}</style></head><body>
__FRAMES__
<pre id="R"></pre>
<script>
window.addEventListener("load", function () {
  var frames = Array.prototype.slice.call(document.querySelectorAll("iframe"));
  // A font is fetched only when something uses it: load Ahem in every frame first (struts use
  // it even with no text), then measure.
  Promise.all(frames.map(function (f) { return f.contentDocument.fonts.load("16px Ahem"); }))
    .then(function () { return Promise.all(frames.map(function (f) { return f.contentDocument.fonts.ready; })); })
    .then(measure, measure);
});
function measure() {
  var out = {};
  document.querySelectorAll("iframe").forEach(function (f) {
    var res = {};
    try {
      var d = f.contentDocument;
      d.querySelectorAll("[data-n]").forEach(function (e) {
        var r = e.getBoundingClientRect();
        var cs = d.defaultView.getComputedStyle(e);
        res[e.getAttribute("data-n")] = [r.x, r.y, r.width, r.height, cs.display];
      });
      // properties Chrome did not take (a value it does not know is dropped from the inline style)
      var dropped = [];
      d.querySelectorAll("[data-n]").forEach(function (e) {
        var given = (e.getAttribute("style") || "").split(";").map(function (s) { return s.split(":")[0].trim(); }).filter(Boolean);
        given.forEach(function (p) { if (p !== "overflow" && e.style.getPropertyValue(p) === "") dropped.push(e.getAttribute("data-n") + ":" + p); });
      });
      res["dropped"] = dropped;
      if (d.fonts.status !== "loaded" || !d.fonts.check("16px Ahem")) res["error"] = "Ahem did not load";
    } catch (err) { res = {error: String(err)}; }
    out[f.id] = res;
  });
  document.getElementById("R").textContent = JSON.stringify(out);
}
</script></body></html>"""


def chrome():
    exe = next((c for c in CHROME_CANDIDATES if os.path.exists(c)), None)
    if not exe:
        sys.exit("Chrome is not installed where it is looked for")
    version = subprocess.run(["powershell", "-NoProfile", "-Command", f"(Get-Item '{exe}').VersionInfo.ProductVersion"],
                             capture_output=True, text=True).stdout.strip()
    return exe, version


def run_page(exe, cases, folder, k):
    frames = []
    for i, c in enumerate(cases):
        w, h = c["viewport"]
        frames.append(f'<iframe id="c{i}" width="{w}" height="{h}" style="width:{w}px;height:{h}px" '
                      f'srcdoc="{html.escape(c["html"].replace("<style>", "<style>" + FONT_FACE, 1), quote=True)}"></iframe>')
    page = os.path.join(folder, f"page{k}.html")
    with open(page, "w", encoding="utf-8") as f:
        f.write(PAGE.replace("__FRAMES__", "\n".join(frames)))
    profile = os.path.join(folder, "chrome-profile")
    out = subprocess.run([exe, "--headless=new", "--disable-gpu", "--user-data-dir=" + profile,
                          "--force-device-scale-factor=1", "--hide-scrollbars", "--allow-file-access-from-files",
                          "--no-first-run", "--disable-extensions", "--window-size=1200,900",
                          "--virtual-time-budget=20000",
                          "--dump-dom", "file:///" + page.replace("\\", "/")],
                         capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=600).stdout
    m = re.search(r'<pre id="R">(.*?)</pre>', out, re.S)
    if not m or not m.group(1).strip():
        sys.exit(f"Chrome gave no answer for page {k}")
    got = json.loads(html.unescape(m.group(1)))
    return [got.get(f"c{i}", {"error": "no answer"}) for i in range(len(cases))]


def fmt(v):
    return "%g" % round(v, 3)


def rect(r):
    return "(" + ", ".join(fmt(v) for v in r) + ")"


def compare(case, measured):
    diffs = []
    if "error" in measured:
        return [{"n": None, "kind": "error", "note": measured["error"]}]
    for b in case["boxes"]:
        ours = [b["x"], b["y"], b["w"], b["h"]]
        m = measured.get(str(b["n"]))
        if m is None:
            diffs.append({"n": b["n"], "kind": b["kind"], "ours": ours, "chrome": None, "note": "no element"})
            continue
        theirs = m[:4]
        if m[4] in ("none", "contents"):
            continue
        if any(abs(a - c) > TOLERANCE for a, c in zip(ours, theirs)):
            diffs.append({"n": b["n"], "kind": b["kind"], "ours": ours, "chrome": theirs})
    ours_ids = {str(b["n"]) for b in case["boxes"]}
    for n, m in measured.items():
        if n == "dropped":
            continue
        if n not in ours_ids and m[4] not in ("none", "contents") and (m[2] or m[3]):
            diffs.append({"n": int(n), "kind": "?", "ours": None, "chrome": m[:4], "note": "no box in Phai"})
    return diffs


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    dump = sys.argv[1]
    report = sys.argv[2] if len(sys.argv) > 2 else os.path.join(dump, "report.md")
    cases = []
    for name in sorted(os.listdir(dump)):
        if name.endswith(".json") and "__" in name:
            with open(os.path.join(dump, name), encoding="utf-8") as f:
                c = json.load(f)
            c["name"] = name[:-5]
            cases.append(c)
    if not cases:
        sys.exit("no layouts in " + dump)
    exe, version = chrome()
    if not os.path.exists(AHEM):
        sys.exit("Ahem.ttf not found (set PHAI_AHEM): " + AHEM)
    folder = tempfile.mkdtemp(prefix="phai-layout-chrome-")
    shutil.copy(AHEM, os.path.join(folder, "Ahem.ttf"))
    try:
        measured = []
        for k in range(0, len(cases), PER_PAGE):
            measured += run_page(exe, cases[k:k + PER_PAGE], folder, k // PER_PAGE)
    finally:
        shutil.rmtree(folder, ignore_errors=True)

    per_file = defaultdict(lambda: [0, 0])
    results = []
    for c, m in zip(cases, measured):
        d = compare(c, m)
        per_file[c["file"]][0 if not d else 1] += 1
        results.append({"name": c["name"], "file": c["file"], "test": c["test"], "index": c["index"],
                        "viewport": c["viewport"], "diffs": d, "dropped": m.get("dropped", [])})
    with open(os.path.join(os.path.dirname(os.path.abspath(report)), "results.json"), "w", encoding="utf-8") as f:
        json.dump({"chrome": version, "results": results}, f, indent=1)

    total = len(results)
    same = sum(1 for r in results if not r["diffs"])
    tests = defaultdict(list)
    for r in results:
        tests[(r["file"], r["test"])].append(r)
    tests_same = sum(1 for v in tests.values() if all(not r["diffs"] for r in v))
    lines = [f"# phai-layout against Chrome {version}", "",
             f"Layouts checked: {total}; the same as Chrome in every box: {same}; differing: {total - same}.",
             f"Tests: {len(tests)}; every layout the same: {tests_same}.", "",
             "Boxes are border boxes in px from the viewport's top-left: (x, y, width, height). "
             f"Tolerance {TOLERANCE} px.", "",
             "| Test file | Layouts | Same | Differ |", "|---|---:|---:|---:|"]
    for f_, (ok, bad) in sorted(per_file.items()):
        lines.append(f"| {f_} | {ok + bad} | {ok} | {bad} |")
    dropped = sorted({p.split(":", 1)[1] for r in results for p in r["dropped"]})
    if dropped:
        lines += ["", "Properties Chrome dropped from some inline style (a value it does not take): " + ", ".join(dropped)]
    for f_ in sorted(per_file):
        bad = [r for r in results if r["file"] == f_ and r["diffs"]]
        if not bad:
            continue
        lines += ["", f"## {f_}", ""]
        for r in bad:
            lines.append(f"- `{r['test']}` #{r['index']} (viewport {r['viewport'][0]}x{r['viewport'][1]})")
            for d in r["diffs"][:MAX_LISTED]:
                note = f" ({d['note']})" if d.get("note") else ""
                ours = rect(d["ours"]) if d.get("ours") else "-"
                theirs = rect(d["chrome"]) if d.get("chrome") else "-"
                lines.append(f"  - box {d['n']} {d['kind']}: Phai {ours}, Chrome {theirs}{note}")
            if len(r["diffs"]) > MAX_LISTED:
                lines.append(f"  - ... and {len(r['diffs']) - MAX_LISTED} boxes more")
            if r["dropped"]:
                lines.append("  - (Chrome does not take: " + ", ".join(r["dropped"]) + ")")
    with open(report, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    print(f"Chrome {version}: {same} of {total} layouts the same; report {report}")


if __name__ == "__main__":
    main()
