# phai-studio.monrak.net on ภาษาไผ่ · PHS

Phai Studio's website (`../site`, PHP) converted by `phs convert` into a PHS site: the same pages, the
What's new list, the Thai/English switch, the download counter and the board, answered by one Rust
program. **Preparation only:** nothing here is deployed; the live site is still the PHP in `../site`
and stays the fallback.

Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)

## What is here

| File | What it is |
|---|---|
| `convert.py` | lays the PHP site out as the web server sees it (as `site/build.py` does: `site/` without its tools, `docs/help` as `help/`, `release.json`) under `public/` of `target/site-phs-src/phai-studio.monrak.net`, changes one line (where the counts are kept, below), then runs `phs convert` into this folder |
| `src/code/public_index.rs`, `public_board.rs` | `index.php` and `board.php` written as Rust by `phs convert` (never edit them: change the PHP and convert again) |
| `pages/[...path].rs` | every address goes to `index.php`, run as PHP's web server runs it |
| `CONVERT.md` | phs convert's report: 0 places to look at, 0 PHP functions missing |
| `Cargo.toml`, `site-phs.phj` | the site and its Phai Studio project (`phs` and `phs-db` by path from `../../phai-phs`) |
| `public/` | not in git: the assets, the guide and `release.json`, copied by `convert.py` |
| `data/` | not in git: what the site writes as it runs (the counts, sessions, the board's database) |

The one line of PHP changed for PHS: `index.php` kept its counts in `__DIR__ . '/storage'`, which under
PHS is `public/storage`, served to anyone and packed into every version (and `phs dev` builds again on
each change there). `convert.py` makes it `(getenv('PHS_DATA') ?: dirname(__DIR__) . '/data') . '/storage'`:
the site's data folder. `site/index.php` itself is not changed.

## Build and run it locally

phai-phs beside this repository, its `phs` built (`cargo build -p phs-cli` in `D:\Project.Rust\phai-phs`).

```
python site-phs/convert.py                     # PHP -> PHS (again after any change to site/ or docs/help)
cd site-phs
phs dev . --listen 127.0.0.1:8792              # build, run, build again on each change: http://127.0.0.1:8792/
phs build .                                    # build only
```

`release.json` is `target/site/release.json` (written by `python site/build.py`, which asks GitHub);
without it `index.php`'s own fallback version is shown.

The PHP site to compare with, on the same staged files:

```
php -d extension=pdo_sqlite -S 127.0.0.1:8791 -t target/site-phs-src/phai-studio.monrak.net/public site/router.php
```

## Compared with the PHP site (2026-12-16)

36 requests asked of both (php 8.2.30 `-S` with `router.php`, and `phs dev`), status, Location,
Content-Type, Set-Cookie and body compared byte for byte, the counts started equal on both sides.

**Byte-identical (status and body): 23 of 36.** The home page in Thai and English by `?lang=`, by the
`lang` cookie and by `Accept-Language`, a bad `?lang=`, a phone's page in both languages, an unknown
path and `/index.php` (which show the home page, as in PHP), `/seen` (a robot and a person: 204, the
`seen` cookie the same), `/download/setup` by HEAD and GET (302 to the same GitHub file, the count + 1
on GET only), the home page after it (the same count), `robots.txt`, and every file tried (CSS, JS,
SVG, JPEG, WOFF2, a page of the guide). Pages and links look the same because they are the same bytes.

Differences left, and why:

| Request | PHP | PHS | Why |
|---|---|---|---|
| every page | - | also sets `phs_csrf` cookie | phs sets its CSRF cookie on every page answer, even though this page checks the PHP's own token (`CSRF = false`); harmless, one more cookie |
| `.css`, `.js`, `.txt`, `.html` files | `charset=UTF-8`, `.js` as `application/javascript` | `charset=utf-8`, `.js` as `text/javascript` | phs's file types (the same meaning; `text/javascript` is today's standard) |
| `/help/` | 200, `help/index.html` | 308 to `/help`, then the home page | phs does not serve a folder's `index.html` and drops a trailing `/`; behind nginx (below) nginx serves `/help/` itself; a fix for phs's file server is written down for phai-phs |
| `/release.json` | 403 (router.php; nginx 404) | 200 | a public file under PHS; the same version facts the page shows. nginx keeps its `location = /release.json { return 404; }` |
| `/storage/counts.json` | 403 | 200, the home page | no such file under PHS (the counts are in `data/`); the address is just an unknown one |
| `/board.php` | 404 | 200, the home page | PHP's built-in server runs `board.php` itself (it refuses); under PHS there is no `board.php` to run, the address is an unknown one |
| `/board`, `/board/c/...`, `/board/t/...`, `/board/admin` (9) | 200 (with `pdo_sqlite`; 404 for a topic that is not there) | 503 after 30 s (`/board/`: 308 to `/board` first) | the board's database: PHS sends PDO to phai-sql (`data/site.phdb`) through its MySQL server in the same program, and the first `CREATE TABLE IF NOT EXISTS topics (...)` never answers (seen with `PHS_DB_LOG=1`, on a fresh file too, with and without `PRAGMA journal_mode = WAL`). For phs-db / phai-sql to fix; until then the board stays on PHP |

Also known, not yet tried: the board's back office signs in through monrak.net's `src/Site.php`, which
`board.php` requires from another folder at run time: under PHS only converted files can be required,
so the back office cannot sign in (it says monrak.net's users were not found).

## What deploying would take (a proposal, not done)

1. **On this machine:** `python site-phs/convert.py`, then
   `phs pack site-phs --target x86_64-unknown-linux-musl --sign ~/.phs/phai-studio.key` gives one signed
   `site-phs.phsa` (the program and `public/`).
2. **On the VPS** (phs 0.2.0 is installed there already for phai-phs.monrak.net): the site's file
   `/etc/phs/sites/phai-studio.toml`:
   ```toml
   listen = "127.0.0.1:9011"      # never on the outside: nginx is in front
   fastcgi = true
   user = "phs"                   # unprivileged, as every phs site; never root
   data = "/var/lib/phs/data/phai-studio"   # PHS_DATA: the counts, sessions, the board's database
   trust_proxy = "127.0.0.1"
   ```
   and the package copied to `/var/lib/phs/sites/phai-studio.phsa` (or `phs deploy` with
   `[package.metadata.phs.deploy]` in `Cargo.toml`); `phs status` shows it running.
3. **nginx keeps TLS** (Let's Encrypt, as today) and sends what is not a file to phs: in the site's
   rewrite file, instead of `try_files ... /index.php`:
   ```nginx
   location ^~ /storage/ { return 404; }
   location = /release.json { return 404; }
   location / {
       root /www/wwwroot/phai-studio.monrak.net/public;   # a copy of public/ from the same pack: nginx serves the files, /help/ too
       try_files $uri $uri/index.html @phs;
   }
   location @phs {
       include fastcgi_params;
       fastcgi_param REQUEST_URI $request_uri;
       fastcgi_pass 127.0.0.1:9011;
       fastcgi_keep_conn on;
   }
   ```
4. **The counts move once:** the live `storage/counts.json` copied to
   `/var/lib/phs/data/phai-studio/storage/counts.json` (owned by `phs`), so the download count goes on.
5. **The board stays on PHP until phs-db answers it** (the table above): nginx can send `/board` to the
   PHP site (`location ^~ /board { try_files $uri /index.php$is_args$args; }` with the PHP location kept),
   or the whole switch waits for it. Going back is one rewrite file: the PHP site is left in place.

Putting it up (the server, its certificate, nginx) is the owner's word, as pushing is.
