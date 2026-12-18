# Phai Studio: the guide for AI agents and contributors

This file is for any AI agent (not only one kind) and for every person who works in this repository.
Phai Studio is part of the Phai family, made by Monrak Net. Read this first, then:

1. **README.md**: what Phai Studio does, for the people who use it.
2. **CONTRIBUTING.md**: how to build and test, what a pull request needs, and the terms of a contribution.
3. **PLAN.md**: the plan and the principles Studio was built on (in Thai).
4. **docs/phaiform.md**: the form format (`.phf`) and what each control can do; **docs/phaiproject.md**: the
   project file (`.phj`) and the workspace (`.phw`); **docs/web.md**: web apps.
5. **docs/requests.md**: what other Phai projects have asked Studio to do ("รอทำ" waiting, "ทำแล้ว" done).
6. **HANDOFF.md**, where a working copy has one (it is kept out of git): where the work stands and what comes next.

## What Phai is

Phai (ไผ่, bamboo) is digital bamboo, given as วิทยาทาน: free to use and to learn from, what people make with it theirs, Thai first.
It is made ready for the day people look for a way out (of Windows, of paid lock-in, of cloud AI): it works
offline, keeps data on the user's own machine, runs on old hardware, and depends on no one's service that could
vanish. That includes AI: Phai AI is to be a local AI, so the work never depends on any one AI provider.

Phai builds its own operating system, database engine, tools to make programs, and the programs themselves.
What looks "too big" is judged by the world after AI: a small team with AI builds what once took large
companies. Phai's own parts are **Rust, written from specifications, as clean as possible**. Apart from the Linux
kernel, everything is Rust, made through Phai Studio. No new C# or .NET work is started.

## Phai Studio is the heart

Phai Studio is a project of its own and the heart of every Phai project. Every Phai program is developed through
it: its windows, forms and screens are designed in Studio and built on Studio's crates (phai-ui, phai-form,
phai-data...). Each project is therefore also a test of Studio. When a project needs something Studio cannot do
yet, Studio is made able to do it (here, with tests), and the project then uses it; nothing is worked around
inside the project. So every project makes Studio better, and every improvement reaches every project.

- **Every project with windows is a Phai Studio project.** The Studio project is the folder itself: `Cargo.toml`
  (Studio's settings under `[package.metadata.phai]`, e.g. the icon, and `[package.metadata.phai-web]` for web
  apps), the forms `*.phf`, and beside each form its `*_ui.rs`, which **Studio writes: never edit `*_ui.rs` by
  hand**. Change the `.phf` in Studio (or as the format allows) and write the program's code in the form's own
  `.rs`. Every Rust project has its project file `<name>.phj` beside Cargo.toml (name, about, what opens first),
  and a workspace file `Phai.phw`, in the folder that holds the Phai repositories side by side, lists them all.
- **What AI can do, Phai Studio must be able to do.** When something is built in code (a look, a shader,
  icons, web pages, a screen), the next step is to make Studio able to make it, so people can.
- Phai Studio stays its own repository: projects depend on it, it does not depend on them (beyond the shared
  engines listed under "Sibling repositories").
- **Doing a request: lift the asking project's code and modify it; do not write it anew.** Read the version the
  request names first, move its layout, drawing and logic into Studio's crate, swap its own canvas, colours and
  data for Studio's, and add only what the shared version needs (the what-if cases, tests).
- Where Studio's reach ends today (Windows programs), growing it is part of the plan: phai-ui's backend for
  Phai Desktop (`crates/phai-ui-os`, `crates/phai-surface`), and Studio itself running on Phai OS.

## Phai Studio is the eldest: the garden check

Nothing slips past Studio. Every working session, when it starts and before it commits, runs Studio's check
of the whole workspace:

```
target\debug\phai-studio.exe check ..\Phai.phw
```

(`apps/studio/src/watch.rs`; build Studio first if the exe is missing; opening `Phai.phw` in Studio shows the
same in Output.) It ends with 1 when it sees something. **If it says:**

1. **A project beside the workspace that is not in it** (a folder with a Cargo.toml or a `.phj`, or "a copy of"
   one in it): tell the maintainers. It is added to `Phai.phw` with its `.phj` only when they decide; a copy is
   never deleted without asking. What is kept out on purpose goes in `Phai.phw`'s `outside` list, and the check
   says nothing of it. A folder with neither a Cargo.toml nor a `.phj` is not counted.
2. **A project of the workspace missing, or without its `.phj`**: that project's own work gives it one
   (Studio: File > Open the folder writes it), or `Phai.phw` is corrected with the maintainers.
3. **A form whose `_ui.rs` is not what this Studio writes** (edited by hand, a form changed outside Studio, or
   written by an older Studio): open the form in Studio and save it, or run `phai-studio --gen <its folder>`,
   build, and commit, in that project. Never edit `_ui.rs` by hand: if Studio cannot write what the program
   needs, that is a request to Studio (3 becomes 4).
4. **Requests still waiting** (docs/requests.md, "รอทำ"): Studio's own work takes them, in the order the
   maintainers set; another project does what it asks for itself, as 5 says.
5. **Children may change the mother.** A project that needs what Studio lacks makes Studio able to do it
   itself, so each helps the other; a request alone is not enough. A request is written only for what cannot be
   done there (a decision on direction, work too big for it: then the request says so; it names who asks, what,
   why, where the version built in code is, and when it is done). Then: lift the project's own code into
   Studio's crate (no rewriting), with Studio's tests passing; commit here only the files that change
   (`git add` by name, never `-A`), the commit message saying which project's work it is; write it in the
   handoff and move the request to "ทำแล้ว" in docs/requests.md; run the check again.
   **Each control grows (a class, a property); no look-alike control is made.** What a control does already is
   not made again: if one project gave the TextBox abilities 1 to 4 and another wants 4 to 6, the second adds
   only 5 and 6. Read first what it does (its page in the guide, docs/phaiform.md, the handoff), use what is
   there, add only what is missing, and grow what is close rather than make a second way. So one TextBox does
   1 to 6 for every project.
6. **A control's properties and methods are the same everywhere; its look is each project's CSS.** What
   changes what the program does or what code calls (Text, Enabled, Checked, Click) is a property or a method of
   the control, for every project; what only changes how it looks (colour, see-through, corners, shadow; a
   Class names a look) is in the project's theme CSS. A transparent button is CSS, not a property. A look the
   theme cannot say yet is added to Studio's theme system once, for everyone, never to one control for one
   project. Today the Windows forms' CSS has rules for 17 kinds (the rest take the theme's colours); a form for
   Phai OS has no CSS yet (its look is written in phai-surface): that is Studio's next step.
   **Freedom on one standard:** every theme speaks the same names - the kinds (`button`, `edit`,
   `checkbox`...), the classes (`primary`, `flat`, `card`...), the variables (`--accent`...) - so anyone's theme
   fits anyone's program and a program can change theme without breaking; Studio keeps the list and checks a
   theme against it.
7. **The mother may always change her children.** Studio's work changes a project built through Studio
   whenever Studio needs it there (its forms' code written again, a line that takes a new Studio ability, as
   `live.css = sheet()` in phai-os's phai-app). Then: first `git status` there, and leave alone every file
   someone else has changed and not committed (wait, or say so); `git add` by name; the commit message saying it
   is Studio's work; the change written in that project's handoff; its tests run. Pushing stays with the
   maintainers, as always.
8. **Changed, then committed.** Whoever changes the other side (a child changing Studio, Studio changing a
   child) commits that change there in the same session, its tests passing; nothing is left uncommitted in
   another's repository. Work that must stop partway is written in that repository's handoff too (whose work,
   what is done, what is left), not only in its own. A release of Studio takes into its `Cargo.lock` only what
   CI can build: a project Studio reads by path (phai-os, phai-sql) must have pushed what the lock names, or
   the lock keeps Studio's own changes alone.

## This repository

A Cargo workspace (version in `Cargo.toml`, edition 2021, Windows with the MSVC toolchain).

| Folder | What it is |
|---|---|
| `apps/studio` | Phai Studio itself: the designer, code editor, build/run/debug, Git, data, reports, help, AI helper (`main.rs`, `designer.rs`, `gen.rs`, `watch.rs` for the garden check, `text.rs` for Thai words...) |
| `apps/gallery` | Every phai-ui control in one window, light and dark, Thai and English |
| `apps/sample` | A program made from a Studio form: proves the generated code builds and runs |
| `apps/setup` | Phai's setup program (installs for one user, shortcuts, uninstaller) |
| `apps/webapp` | A web app in a window of its own, drawn by Phai Web Runtime |
| `crates/phai-ui` | Win32 windows the Windows 11 way, themed with CSS, Thai and English built in |
| `crates/phai-form` | The form file (`.phf`): read, check, write, generate Rust from it, build it live |
| `crates/phai-design` | Windows' spacing, and the windows every program has, ready made |
| `crates/phai-editor` | Phai's code editor (Monaco's design in Rust and Win32) |
| `crates/phai-data` | Data connections: MySQL / MariaDB, PostgreSQL, phai-sql files, through SSH |
| `crates/phai-debug` | A debugger for Rust programs on Windows (debug API, dbghelp) |
| `crates/phai-chart` | Charts drawn on any surface (GDI+ on Windows, a canvas on the web) |
| `crates/phai-counter` | CSS Counter Styles (๑ ๒ ๓, ก ข ค, roman...) and `@counter-style` |
| `crates/phai-theme` | Themes as a small, strict CSS, read the same by phai-ui and phai-surface |
| `crates/phai-surface` | Forms for Phai OS (`platform = "phai"`), drawn by Phai itself onto pixels |
| `crates/phai-gpu` | The water-drop glass look drawn by the graphics card (WGSL), with a CPU fallback |
| `crates/phai-icon` | Phai's icons: a subset of SVG Tiny 1.2, drawn to pixels and PNG |
| `crates/phai-gzip` | Compression from the RFCs: DEFLATE, zlib, gzip both ways; Brotli and Zstandard read; streams with a limit (from phai-os, 2026-12-16) |
| `crates/phai-image` | Pictures read from their specs: PNG and APNG, JPEG, GIF89a, WebP (lossless, lossy, alpha, animation); EXIF orientation and ICC; straight RGBA as phai-surface holds it, with a pixel limit (from phai-os, 2026-12-16) |
| `crates/phai-ui-os` | Phai forms on Linux (Phai Desktop), drawn with phai-surface, run by phai-app |
| `crates/phai-web` | Phai forms in a browser (WebAssembly, installable as a PWA) |
| `crates/phai-webview` | A web page in a Phai program, drawn by Phai Web Runtime |
| `crates/phai-pack` | A program's files packed onto the end of the setup program |
| `crates/phai-update` | Help > Check for Updates from a program's GitHub Releases, checked by SHA-256 |
| `docs/` | Format specs, plans, the guide (`docs/help`, generated from `docs/help-src`) |
| `site/` | The website (PHP) |

### Sibling repositories

Some crates use Phai's shared engines by path, so these repositories must sit beside this one (as CI arranges
in `.github/workflows/check.yml`):

- `../phai-sql` (phai-data opens database files with it)
- `../phai-os` (phai-data uses `crates/phai-ssh`; phai-update uses `crates/phai-crypto`; phai-ui-os uses
  `crates/phai-app`)

### Build and test

```
cargo run -p phai-studio                                  # Studio
cargo test --workspace                                    # every test
cargo test -p phai-surface                                # one crate's tests
cargo run -p phai-studio -- apps/sample/src/main_window.phf
cargo run -p phai-studio -- --gen <folder>                # write every form's _ui.rs in a folder again
target\debug\phai-studio.exe check ..\Phai.phw            # the garden check
cargo check --locked -p phai-ui --no-default-features --all-targets   # what CI checks
```

Windows are checked by their picture: set `PHAI_SHOT=out.png`.

## Code and writing rules

- One change at a time, with a test where the change can be tested. `cargo test --workspace` passes, with no
  new warnings.
- Every sentence a user sees has its Thai beside it (`apps/studio/src/text.rs`); a test fails otherwise.
- Comments and commit messages say what the code does for the user, in plain English. A commit says which
  project's work it is when it comes from another project's need.
- Never edit a `*_ui.rs` by hand (see above).
- Everything here is under the Phai License 1.1 (LICENSE; the libraries go with the programs people make, sold or
  not); releases up to 0.2.26 keep the licences they came under (NOTICE). Parts by others keep theirs.

## Standing rules (every Phai repository)

- **Every app is built for both Linux and Windows** (decided 2026-12-16). A program people run (Phai Studio, Phai DB Studio,
  Phai Desk, every program made with Studio) is built and released for Windows (x86-64) and Linux (x86-64, and ARM64 where it
  runs) from the same source, every release; what is bound to Win32 lives only in phai-ui's backends. A release that builds for
  one alone is not finished: say which part stops the other and fix it there (Studio's crates first).
- **Commit locally. Pushing and releasing are decided by the maintainers.**
- **Every Phai repository carries the owner's signature: `Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun)`**
  (the owner, 2026-12-12: whoever uses a Phai program or builds on it must carry this signature). It goes in every
  LICENSE and NOTICE, Cargo.toml's `authors`, each program's About page and its file properties (LegalCopyright);
  in Thai text the name in brackets may be กีรติ กิตติคุณ. A new repository or program starts with it; older lines
  (`Monrak Net`, `Monrak Net Co., Ltd.`) are changed when met. Websites' short footers may stay `© Monrak Net`.
- **Nothing is downloaded from outside without the maintainers agreeing first** (crates, toolchains, packages,
  models, data).
- **Claims need evidence.** "Works" means run where it will run, with the numbers written down.
- **Think ahead: "what if...".** Before writing, list every way it can go (a script or a late stylesheet changes
  it, it is removed, nested, zoomed, off screen, right-to-left, in an iframe, under fast or odd input) and how
  much it must bear (thousands of items, huge pages, long sessions that only add, fast repeats): no work that
  grows as the square of the count, nothing that keeps growing without being cleared. Write the code for each,
  in the same change, and test those that can be tested. A gap nobody has seen yet is still a gap: never leave a
  known one as "rare".
- **Phai's own engines are written from specifications**, phase by phase, each with a test that checks it
  against the spec or a reference program. Not wrappers. Never copy GPL code into Phai's code.
- **No screen is written in a project's code: everything comes out of Phai Studio.** Every window, screen, bar,
  panel, dock, dialog and icon of a Phai program is designed in Studio (a `.phf` form, Studio's icons and
  themes) and drawn by Studio's crates (phai-ui, phai-surface); a project's own code gives the data and answers
  the events, it never lays out or paints a screen itself (no places, sizes and colours of a screen written in
  its code). When Studio cannot make what is wanted, make Studio able to (children change the mother), then use
  it: never write it in the project "for now". Screens already written in a project's code (phai-os's
  phai-display `shell.rs`: the top bar, the dock, the program panel, the login and setup screens...) are moved
  into Studio one by one, and no new one is added.
- **Fix gaps in the shared layer.** When a product needs something its foundation lacks (Studio's crates,
  phai-sql), fix it there with tests, so every project gains. Work across Phai repositories is normal.
- **A request is done by lifting the asking project's code and modifying it, not by writing it anew.**
- **Thai is drawn right or not at all**, and Thai comes first for people; Linux console text is English.
- **Free software only** as targets and parts; skip paid-only things.
- **One licence for every Phai project: the Phai License 1.1 (ใบอนุญาตไผ่ 1.1).** Free to use, to read and to learn
  from; changing a project and compiling or giving out the changed version needs a licence signed by Kirati
  Kittikhun, while Phai's own releases may be passed on unchanged; what people make with Phai is theirs to sell; selling the project itself, above all renamed, needs a
  licence signed by Kirati Kittikhun; the name and any signature the software puts on its output stay. The one text
  is `LICENSES/Phai-License-1.1.md` in Phai Studio's repository; every repository's `LICENSE` is a byte-for-byte copy
  of it (Cargo.toml `license-file`, never an SPDX name), changed only there, and every program's About reads it from
  `phai_ui::license` (its name, the signature, the whole text), never words of its own. Parts by others keep their
  own licences in NOTICE / LICENSES. Releases made before carry the licence they had (1.0, which let anyone change and share, until 2026-12-18). Never call a Phai project
  "open source" (it is free, not OSI open source). Website copy never names other products to compare.
- **Back the project's direction.** Don't answer each idea with "but". Raise a risk once, briefly, only when it
  changes a decision in front of you.
- **AI is a tool people choose, never pushed on them.** No Phai program has AI built in: no AI button, no model in
  its installer, nothing running behind. Phai AI is a program of its own that people choose to install; it runs on
  the machine, free, with no account and no monthly fee, never offers itself, and leaves nothing behind when removed.
  Only when it is installed may a program add plain menu items (translate this page, summarise) that appear when
  people ask. Every Phai program does all its work without AI.
- **A blueprint is the design only.** It says what is built, its parts, how they fit, the phases and what
  "done" means, in the present tense: no names, dates or quoted orders. An order that changes the design rewrites
  that section (never added below the old text), and the order itself, with its date and reason, goes in the
  repository's `docs/decisions.md` (added to only, each entry naming the section it changed); progress goes in HANDOFF.
  A matter several projects share is written once, in the blueprint of the project that owns it, and the others link
  to it instead of restating it. When two blueprints disagree, follow neither: ask the owner, then rewrite the side
  that lost.
- **Write down what you did** in the handoff, so the next person or AI can carry on.
- **Found it, fix it** (2026-12-15). What is wrong and met while
  working (a test behind the code, a broken link, words that disagree, a bug, a hole) is fixed in the same work, with its
  test, and told after: what was found and how it was fixed. Not asked first. Ask first only for: (1) direction the
  blueprint or docs/decisions.md does not answer, or two blueprints that disagree; (2) what cannot be undone or goes
  outside (push, delete, download, send); (3) another session's uncommitted files; (4) choices that truly differ in
  result. Even then, write the proposal for the owner to correct, not a bare question, and go on with what does not
  wait on the answer.
- **Test what was changed** (2026-12-15). While working, run only the tests of what
  was changed (`cargo test -p CRATE --test FILE NAME`); before the commit, run the changed crates' whole suites once and
  write the result down; the whole workspace only when a crate others use was changed. Run once and keep the output in
  a file to read again, never run again to see another part of the same result. One profile through the work (debug;
  release only for long fuzz rounds or measuring speed). Slow tests are short by default and long by a variable (as
  phai-http's fuzz: 20,000 rounds, 1,000,000 with PHAI_FUZZ_ROUNDS). How long is right: the tests of the part changed
  within 10 seconds, or that test is too slow and is a gap to fix (fewer rounds, split it); a crate's whole suite within
  1 minute, or it runs in the background while other work goes on and the crate is written down to be made faster;
  long fuzz rounds and tests across machines only for a certificate or a release.

## Working beside others

Other people may be working in this repository and in sibling repositories at the same time.

- Touch only the repository you work in, with the two exceptions between Studio and its children above (any
  project may change Studio; Studio's work may change any project built through it).
- Before committing, `git status`; leave alone files someone else has changed and not committed. `git add`
  files by name, never `-A`.
- Heavy disk work (scanning or copying whole folders, `target/` included) slows others' long-running tests:
  do it when nothing else is running.

## The garden: Phai's repositories

| Repository | What it is |
|---|---|
| Phai Studio (`kirati-ai/phai-studio`) | This repository: design Windows programs in Rust (phai-ui, phai-form, phai-data, phai-editor...) |
| phai-sql (`kirati-ai/phai-sql`) | Phai's database engine (SQLite files, SQLCipher encryption, a MySQL server) |
| Phai Database Studio (`kirati-ai/phai-dbstudio`) | Design and look into phai-sql, MySQL and PostgreSQL (made with Studio) |
| Phai OS (`kirati-ai/phai-os`) | Alpine + Rust: `server/` Phai Server, `desktop/` Phai Desktop |
| Phai Desk (`kirati-ai/phai-desk`) | Remote support and IT assets (Rust agent; console made with Studio) |
| Phai Browser | Phai's web browser, a Rust shell designed in Studio on Servo with Phai's patches (Thai numbers, `@counter-style`); its engine is Phai Web Runtime, which Studio's browser control uses |
| Phai Suite | A server plus all Phai programs, installed in one go (moving onto Phai Server) |
| Phai ERP (phai-erp.monrak.net) | Thai ERP on the web (PHP), MIT |

How they fit: Phai Studio makes the programs (Phai Desk's console, Phai Database Studio, Phai OS's own apps);
phai-sql is the database under them; Phai OS is the system they run on, with Phai Server in the office and Phai
Desktop on the desks.
