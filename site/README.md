# phai-studio.monrak.net: สตูดิโอไผ่ · Phai Studio's website, on ภาษาไผ่ · PHS

Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)

The site was PHP (index.php, board.php) and the guide plain `.html` until 2026-12-18, when the owner asked that
Phai's websites be PHS only ("ต้องเป็น .phs เท่านั้น"). Every page is now a `.phs` page that `phs serve` runs on
the VPS, its addresses without `.html`, Thai and English by `?lang=en` (and the PHP site's `lang` cookie and the
browser's language, as before).

| Address | Page |
|---|---|
| `/` | `pages/index.phs`, its words in Thai and English in `src/words.rs` (moved from index.php's `$T`) |
| `/help`, `/help/ctl-button` ... | the Thai guide: `pages/help/*.phs`, written by `build.py` from `../docs/help` (the pages Studio opens with F1); its css, script and pictures in `public/help/` |
| `/board` ... | ชุมชนคนรัก Rust (board.php before): `pages/board/`, `src/board.rs`; Phai SQL's `board.phdb` in the data folder |
| `/download/setup`, `/download/linux-x86_64`, `/download/linux-aarch64` | counts a download (GET, not HEAD) in the one total, 302 to that file on GitHub; a release without that Linux file: 302 to GitHub's releases page, not counted |
| `/seen` | POST with the page's CSRF token: a person counted once (`seen` cookie, a year); robots are nobody |
| `/demo/shop` | the guide's example phone app (Studio's Publish Web App), its files in `public/demo/` |

The counts are `counts.json` in the site's data folder (`$PHS_DATA`; on the server
`/var/lib/phs/data/phai-studio-website/`), `{"visitors":N,"downloads":N}` as the PHP site kept it. A damaged file
is never written over (the count shows 0 and the log says so), so no count goes back to 0.

The board's back office (`/board/admin`): the people in `board-admins` in the data folder, a line `name:hash` each
(bcrypt as monrak.net keeps them, or SHA-512-crypt); a wrong password waits longer each time.

## Build and run

phai-phs, phai-os and phai-sql beside this repository (`../../phai-phs` ...), their `phs` built.

```
python site/build.py                 # the guide's pages, and src/release.txt from GitHub (gh)
cd site
phs dev . --listen 127.0.0.1:8790    # http://127.0.0.1:8790/
cargo test --offline                 # numbers, counts, a post's text
phs audit .
```

## Put up

`sh site/deploy.sh` (the owner's word each time): builds from the last commits of phai-studio, phai-phs, phai-os
and phai-sql, packs one signed `.phsa` (`~/.phs/phai-studio-website.key`) and `phs put`s it on the VPS, where
`/etc/phs/sites/phai-studio-website.toml` listens on 127.0.0.1:9103 behind aaPanel's proxy. `nginx-rewrite.conf` is
aaPanel's rewrite file for the site: the PHP site's addresses (`/help/X.html`, `/index.php` ...) 301 to the new ones.

A new release: add it to "มีอะไรใหม่" in `src/words.rs` (`hist`, Thai and English, the big things only), commit,
then `sh site/deploy.sh` (build.py reads the new version from GitHub).
