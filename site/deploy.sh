#!/bin/sh
# Puts the site up at https://phai-studio.monrak.net/, run by phs serve on 118.27.149.7 (the owner, 2026-12-18:
# "ต้องเป็น .phs เท่านั้น", "ฝากเว็บ Studio กับ SQL ย้ายไป .phs ด้วย"), as phai-os.monrak.net is:
#   - the site packed as one signed .phsa (phs pack, key ~/.phs/phai-studio-website.key; its .pub in the server's /etc/phs/keys)
#   - /etc/phs/sites/phai-studio-website.toml: listen 127.0.0.1:9103; aaPanel's proxy sends the site there; aaPanel's
#     rewrite file for the site sends the PHP site's addresses (/help/X.html, /index.php ...) on, 301 (nginx-rewrite.conf)
#   - sudo phs put on the server: phs serve checks every page of the new version and swaps with no gap
# The site, PHS and the crates it reads are built from the last commits of phai-studio, phai-phs, phai-os and
# phai-sql (git archive into a scratch folder), so no session's uncommitted work goes live; build.py there writes
# the guide's pages from docs/help and asks GitHub for the newest release. Run from anywhere: sh site/deploy.sh.
# The download and visitor counts and the board stay on the server (/var/lib/phs/data/phai-studio-website).
# Putting it up is the owner's word, every time.
set -eu
PHAI=${PHAI:-D:/Project.Rust}
KEY=${KEY:-$HOME/.phs/phai-studio-website.key}
HOST=ubuntu@118.27.149.7
SSHKEY=$HOME/.ssh/phaicity_vps
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT

mkdir -p "$W/phai-phs" "$W/phai-os" "$W/phai-studio" "$W/phai-sql"
git -C "$PHAI/phai-phs" archive HEAD | tar -x -C "$W/phai-phs"
git -C "$PHAI/phai-os" archive HEAD Cargo.toml LICENSE crates | tar -x -C "$W/phai-os"
git -C "$PHAI/phai-studio" archive HEAD Cargo.toml LICENSE crates apps docs/help site | tar -x -C "$W/phai-studio"
git -C "$PHAI/phai-sql" archive HEAD | tar -x -C "$W/phai-sql"
for r in phai-studio phai-phs phai-os phai-sql; do echo "$r $(git -C "$PHAI/$r" rev-parse --short HEAD)"; done
cargo build --offline -q -p phs-cli --manifest-path "$W/phai-phs/Cargo.toml"
PHS="$W/phai-phs/target/debug/phs"

# the site, reading those crates by its own relative paths (../../phai-phs ...)
( cd "$W/phai-studio/site" && python build.py && "$PHS" pack --target x86_64-unknown-linux-musl --sign "$KEY" --out ../site.phsa )

scp -q -i "$SSHKEY" "$W/phai-studio/site.phsa" "$HOST:/tmp/phai-studio-website.phsa"
ssh -i "$SSHKEY" "$HOST" 'sudo phs put phai-studio-website /tmp/phai-studio-website.phsa --wait 120; rc=$?; rm -f /tmp/phai-studio-website.phsa; exit $rc'
for u in / "/?lang=en" /help /help/ctl-button /board /demo/shop; do
    echo "https://phai-studio.monrak.net$u $(curl -s -o /dev/null -A "Mozilla/5.0 (deploy check)" -w "%{http_code}" "https://phai-studio.monrak.net$u")"
done
