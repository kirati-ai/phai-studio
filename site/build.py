"""Readies phai-studio.monrak.net, a site of ภาษาไผ่ · PHS, before phs builds it:

  - the Thai guide (../docs/help, the same pages Studio opens with F1) as pages/help/*.phs, each
    address without .html (/help/ctl-button), and its css, script and pictures in public/help/;
  - src/release.txt: the newest release on GitHub (version, files, sizes, SHA-256), read with gh.

    python site/build.py               # then: cd site && phs dev . --listen 127.0.0.1:8790
    python site/build.py --no-release  # keep src/release.txt as it is (no GitHub)

What it writes is not kept in git (.gitignore): docs/help and GitHub are their source.
"""

import json
import re
import shutil
import subprocess
import sys
from datetime import datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
HELP = ROOT / "docs" / "help"


def release():
    """The newest release, read from GitHub with gh, as `key=value` lines."""
    try:
        raw = subprocess.run(
            ["gh", "release", "view", "-R", "kirati-ai/phai-studio", "--json", "tagName,publishedAt,assets"],
            capture_output=True, text=True, check=True,
        ).stdout
    except (OSError, subprocess.CalledProcessError) as e:
        sys.exit(f"could not read the release from GitHub: {e}")
    r = json.loads(raw)
    setup = next(a for a in r["assets"] if a["name"].endswith("-setup.exe"))
    sha = lambda a: (a.get("digest") or "").removeprefix("sha256:")
    # the day in Thailand (UTC+7), where the site's readers are: a release at 23:22 UTC is the next day there
    day = (datetime.fromisoformat(r["publishedAt"].replace("Z", "+00:00")) + timedelta(hours=7)).strftime("%Y-%m-%d")
    lines = [
        f"version={r['tagName'].lstrip('v')}",
        f"file={setup['name']}",
        f"size={setup['size']}",
        f"sha256={sha(setup)}",
        f"date={day}",
    ]
    # Linux: one tar.gz for each machine (phai-studio-VERSION-linux-ARCH.tar.gz)
    for a in sorted(r["assets"], key=lambda a: a["name"]):
        if "-linux-" in a["name"] and a["name"].endswith(".tar.gz"):
            arch = a["name"].rsplit("-linux-", 1)[1].removesuffix(".tar.gz")
            lines.append(f"linux={arch}|{a['name']}|{a['size']}|{sha(a)}")
    return "\n".join(lines) + "\n"


def page(html: str, name: str) -> str:
    """A guide page as a .phs page: its links whole and without .html. A page of the guide has no
    `<?` (it would be read as PHS): stop rather than publish it wrong."""
    if "<?" in html:
        sys.exit(f"docs/help/{name}: '<?' in the page; write it as &lt;? in the guide's source")

    def link(m):
        attr, target, anchor = m.group(1), m.group(2), m.group(3) or ""
        if target == "index":
            return f'{attr}="/help{anchor}"'
        return f'{attr}="/help/{target}{anchor}"'

    html = re.sub(r'(href)="([A-Za-z0-9_-]+)\.html(#[^"]*)?"', link, html)
    html = re.sub(r'(href|src)="((?:help\.css|help\.js|icons/|img/)[^"]*)"', lambda m: f'{m.group(1)}="/help/{m.group(2)}"', html)
    left = re.findall(r'(?:href|src)="(?!https?:|mailto:|#|/)([^"]*)"', html)
    if left:
        sys.exit(f"docs/help/{name}: addresses not made whole: {sorted(set(left))[:5]}")
    return f"<?# The Thai guide's page {name}, written by build.py from docs/help: do not edit (change the guide). ?>\n" + html


def main():
    pages = HERE / "pages" / "help"
    public = HERE / "public" / "help"
    for d in (pages, public):
        if d.exists():
            shutil.rmtree(d)
    pages.mkdir(parents=True)
    public.mkdir(parents=True)
    n = 0
    for f in sorted(HELP.glob("*.html")):
        text = f.read_text(encoding="utf-8")
        (pages / f"{f.stem}.phs").write_text(page(text, f.name), encoding="utf-8", newline="\n")
        n += 1
    for f in HELP.iterdir():
        if f.is_dir():
            shutil.copytree(f, public / f.name)
        elif f.suffix != ".html":
            shutil.copy2(f, public / f.name)
    print(f"the guide: {n} pages in pages/help, its files in public/help")
    if "--no-release" not in sys.argv:
        (HERE / "src" / "release.txt").write_text(release(), encoding="utf-8", newline="\n")
        print("src/release.txt from GitHub")
    elif not (HERE / "src" / "release.txt").exists():
        sys.exit("no src/release.txt: run without --no-release once")


if __name__ == "__main__":
    main()
