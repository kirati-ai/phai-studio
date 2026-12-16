"""Converts phai-studio.monrak.net (site/, PHP) into this folder, a site of ภาษาไผ่ · PHS (phs convert).

    python site-phs/convert.py          # then: phs dev site-phs   (or phs build site-phs)

The PHP site's web root is its own folder (index.php at the top); a PHS site's web root is public/.
So the PHP site is first laid out as build.py lays it out for the web server (target/site: site/
without build.py, router.php, deploy.sh and storage, the Thai guide from docs/help as help/, and
release.json), but under public/ of a staging folder (target/site-phs-src), and phs convert reads that:
index.php and board.php become Rust in src/code/, everything else is copied into public/ as it is.

release.json is target/site's, written by build.py from GitHub (gh); when there is none, index.php's
own fallback is used. Nothing is downloaded here.
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
SITE = ROOT / "site"
STAGE = ROOT / "target" / "site-phs-src" / "phai-studio.monrak.net"
# not the web site's: build.py's own list, and the PHP web server's settings (nginx, Apache)
SKIP = {"build.py", "router.php", "deploy.sh", "storage", "__pycache__", "nginx.conf.example", ".htaccess"}


def phs() -> str:
    """The phs program: $PHS, else the newest build in phai-phs beside this repository, else phs on PATH."""
    import os
    if os.environ.get("PHS"):
        return os.environ["PHS"]
    builds = [ROOT.parent / "phai-phs" / "target" / k / n for k in ("release", "debug") for n in ("phs.exe", "phs")]
    builds = [p for p in builds if p.is_file()]
    if builds:
        return str(max(builds, key=lambda p: p.stat().st_mtime))
    if shutil.which("phs"):
        return shutil.which("phs")
    sys.exit("no phs: build it in phai-phs (cargo build -p phs-cli) or put it on PATH")


def main():
    if STAGE.exists():
        shutil.rmtree(STAGE)
    public = STAGE / "public"
    public.mkdir(parents=True)
    for p in SITE.iterdir():
        if p.name in SKIP:
            continue
        if p.is_dir():
            shutil.copytree(p, public / p.name)
        else:
            shutil.copy2(p, public / p.name)
    shutil.copytree(ROOT / "docs" / "help", public / "help")
    release = ROOT / "target" / "site" / "release.json"
    if release.is_file():
        shutil.copy2(release, public / "release.json")
    else:
        print("no target/site/release.json (python site/build.py writes it): index.php's fallback is used")
    # What the site writes as it runs (the counts; the board's session answers) is not under public/,
    # which phs serves to anyone and packs into each version (phs dev builds again on every change
    # there): it goes to the site's data folder, $PHS_DATA (phs serve gives it) or data/ beside
    # public/ when run with phs dev. The one line of the PHP changed for PHS; the PHP served for
    # comparison (php -S on the staging folder) has the same line.
    index = public / "index.php"
    text = index.read_bytes().decode("utf-8")
    old = "$storage = __DIR__ . '/storage';"
    new = "$storage = (getenv('PHS_DATA') ?: dirname(__DIR__) . '/data') . '/storage';"
    if text.count(old) != 1:
        sys.exit(f"index.php: the line {old} is not there once: look at where the site keeps its storage now")
    index.write_bytes(text.replace(old, new).encode("utf-8"))
    r = subprocess.run([phs(), "convert", str(STAGE), "--out", str(HERE)])
    sys.exit(r.returncode)


if __name__ == "__main__":
    main()
