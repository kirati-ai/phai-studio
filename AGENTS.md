# Instructions for AI assistants (any assistant, not only Claude)

Phai Studio, part of the Phai family by Monrak Net. Read this first, then:

1. **HANDOFF.md**, its last sections: where the work stands and what comes next.
2. **PLAN.md** and **CONTRIBUTING.md**: the plan, and how to build and test.
3. **docs/phaiform.md**: the form format and what each control can do.

## The owner

- Kirati Kittikhun (รุ่ง), Monrak Net, writes in Thai. **Answer in Thai, and address them as
  เจ้านาย, never คุณ.**
- They lead; the assistant builds. Work through the next item without asking at each step, but
  decisions about direction are theirs.

## Standing rules (every Phai repository)

- **Commit locally. Push only when the owner says so.**
- **Ask before downloading** anything from outside (crates, toolchains, packages, models, data).
- **Claims need evidence.** "Works" means run where it will run, with the numbers written down.
- **Think ahead: "what if..."** (the owner, 2026-12-06: "เราจะรอให้เกิดขึ้นก่อนไม่ได้ เราจะต้องสมมติฐานก่อนว่า ถ้า...").
  And 2026-12-06: "ต้องสมมติฐาน เหตุการณ์ที่จะเกิดขึ้น มีได้กี่ทาง รับได้มากน้อยแค่ไหน และเขียน code ออกมารองรับ".
  Before writing, list every way it can go (a script or a late stylesheet changes it, it is removed,
  nested, zoomed, off screen, right-to-left, in an iframe, under fast or odd input) and how much it
  must bear (thousands of items, huge pages, long sessions that only add, fast repeats): no work that
  grows as the square of the count, nothing that keeps growing without being cleared. Write the code
  for each, in the same change, and test those that can be tested. A gap nobody has seen yet is
  still a gap: never leave a known one as "rare".
- **Phai's own engines are written from specifications**, phase by phase, each with a test that
  checks it against the spec or a reference program. Not wrappers. Never copy GPL code into Phai's code.
- **No screen is written in a project's code: everything comes out of Phai Studio** (the owner, 2026-12-08:
  "ทุกอย่าง ต้องออกจาก phai studio ทั้งหมด"). Every window, screen, bar, panel, dock, dialog and icon of a
  Phai program is designed in Studio (a `.phf` form, Studio's icons and themes) and drawn by Studio's
  crates (phai-ui, phai-surface); a project's own code gives the data and answers the events, it never
  lays out or paints a screen itself (no places, sizes and colours of a screen written in its code).
  When Studio cannot make what is wanted, make Studio able to (children change the mother), then use
  it: never write it in the project "for now". Screens already written in a project's code
  (phai-display's `shell.rs`: the top bar, the dock, the program panel, the login and setup screens...)
  are moved into Studio one by one, and no new one is added.
- **Fix gaps in the shared layer.** When a product needs something its foundation lacks (Phai
  Studio's crates, phai-sql), fix it there with tests, so every project gains. Work across Phai
  repositories is normal.
- **A request is done by lifting the asking project's code and modifying it, not by writing it
  anew** (the owner, 2026-12-06: "เอา code จากโปรเจคนั้นมา modify จะดีกว่า เขียนใหม่ เสียเวลา").
- **Thai is drawn right or not at all**, and Thai comes first for people; Linux console text is English.
- **Free software only** as targets and parts; skip paid-only things.
- **Phai Studio's licence is PolyForm Perimeter 1.0.1** (its runtime libraries are MIT): never call
  Studio "open source". Website copy never names other products to compare.
- **Back the owner's vision.** Don't answer each idea with "but". Raise a risk once, briefly, only
  when it changes a decision in front of you. What looks "too big" is judged by the world before AI.
- Write down what you did, as the repository's handoff does, so the next person or AI can carry on.

## Phai Studio is the eldest (in step with D:\Project.Rust\CLAUDE.md)

- **Phai Studio is the eldest: nothing slips past it** (the owner, 2026-12-06: "ฉันให้ phai studio เป็นพี่ใหญ่สุดเลยใน
  project ของฉันทั้งหมด ทุกอย่างต้องมาผ่าน phai studio", "ใหญ่สุดแล้ว จะต้องรอดสายตาเราไม่ได้"). Every session, when it
  starts and before it commits, runs Studio's check of the whole garden:
  `D:\Project.Rust\phai-studio\target\debug\phai-studio.exe check D:\Project.Rust\Phai.phw`
  (Studio's `apps/studio/src/watch.rs`; build Studio first if the exe is missing; opening Phai.phw in Studio shows
  the same in Output). It ends with 1 when it sees something. **If it says:**
  1. **a project beside the workspace that is not in it** (a folder with a Cargo.toml or a `.phj`; "a copy of" one
     in it): tell the owner. Add it to Phai.phw with its `.phj` only when the owner says; a copy is never deleted
     without asking; what the owner keeps out goes in Phai.phw's `outside` and the check says nothing of it
     (phai-sql-fast, phai-sql-gemini-carbon, 2026-12-06: "ปล่อยไว้นอก workspace"). phai-suite waits (the owner, 2026-12-06: "ยังก่อน มันเป็น project เริ่มแรก"): it has neither,
     so the check does not count it.
  2. **a project of the workspace missing, or without its `.phj`**: the project's own session gives it one
     (Studio: File > Open the folder writes it), or Phai.phw is corrected with the owner.
  3. **a form whose `_ui.rs` is not what this Studio writes** (edited by hand, a form changed outside Studio, or
     written by an older Studio): the project's own session opens the form in Studio and saves it, or runs
     `phai-studio --gen <its folder>`, builds, and commits. Never edit `_ui.rs` by hand: if Studio cannot write
     what the program needs, that is a request to Studio (3 becomes 4).
  4. **requests still waiting** (phai-studio/docs/requests.md, "รอทำ"): Studio's session takes them, in the order
     the owner gives; another project's session does what it asks for itself, as 5 says.
  5. **children may change the mother** (the owner, 2026-12-06: "บางที project ลูกๆ ก็มาแก้ไข project แม่ได้ด้วย",
     "ลงไปเลย เกื้อกุลกัน", "จะมา request อย่างเดียวไม่ได้"): a project's session that needs what Studio lacks
     makes Studio able to do it itself (as phai-os's session did for Look 2 that day), so each helps the other; a
     request alone is not enough. A request is written only for what the session cannot do there (the owner's
     decision on direction, work too big for it: then the request says so). Then: lift the project's own code into
     Studio's crate (no rewriting), with Studio's tests passing; commit in phai-studio only the files it changed
     (another session may be at work there: `git add` by name, never `-A`), the commit saying whose session it is;
     write it in Studio's HANDOFF and move the request to "ทำแล้ว" in docs/requests.md; run the check again. Each
     control grows (a class, a property), no look-alike control is made. **What a control does already is not made
     again** (the owner, 2026-12-06: if phai-os gave the TextBox 1, 2, 3, 4 and phai-desk wants 4, 5, 6, phai-desk
     adds only 5 and 6): read first what it does (its page in the guide, docs/phaiform.md, Studio's HANDOFF), use
     what is there, add only what is missing, and grow what is close rather than make a second way. So one TextBox
     does 1 to 6 for every project.
  6. **a control's properties and methods are the same everywhere; its look is each project's CSS** (the owner,
     2026-12-06: "css ต่างกัน แต่ properties และ method ไม่ต่างกัน"; a transparent button is CSS, not a property).
     What changes what the program does or what code calls (Text, Enabled, Checked, Click) is a property or a
     method of the control, for every project; what only changes how it looks (colour, see-through, corners,
     shadow; a Class names a look) is in the project's theme CSS. A look the theme cannot say yet is added to
     Studio's theme system once, for everyone, never to one control for one project. Today the Windows forms'
     CSS has rules for 17 kinds (the rest take the theme's colours); a form for Phai OS has no CSS yet (its look
     is written in phai-surface): Studio's next step (Studio's HANDOFF). **Freedom on one standard** (the
     owner, 2026-12-06: "อิสระของคนสร้างงาน สร้างโปรแกรม มันต้องเป็น standardize"): every theme speaks the same
     names - the kinds (`button`, `edit`, `checkbox`...), the classes (`primary`, `flat`, `card`...), the
     variables (`--accent`...) - so anyone's theme fits anyone's program and a program can change theme
     without breaking; Studio keeps the list and checks a theme against it.
  7. **the mother may always change her children** (the owner, 2026-12-06: "project แม่ สามารถ แก้ไข project ลูกได้เสมอ"):
     Studio's session changes a project that is built through Studio whenever Studio's work needs it there (its
     forms' code written again, a line that takes a new Studio ability, as `live.css = sheet()` in phai-os's phai-app).
     Then: first `git status` there, and leave alone every file another session has changed and not committed
     (wait, or say so); `git add` by name; the commit saying it is Studio's session; the change written in that
     project's HANDOFF; its tests run. Pushing it is the owner's word, as always.

## Why Phai exists

Phai (ไผ่, bamboo) is digital bamboo, given as วิทยาทาน: free to use, to learn from and to build
on, Thai first. The owner looks ten years ahead and prepares now, so that when people look for a
way out (of Windows, of paid lock-in, of cloud AI) Phai is ready: it works offline, keeps data on
the owner's machine, runs on old hardware, and depends on no one's service that could vanish.
That includes AI: Phai AI is to be a local AI, so the work never depends on any one AI provider.

## The garden

| Repository | What it is |
|---|---|
| D:\Project.NET\phai-studio | Phai Studio: design Windows programs in Rust (phai-ui, phai-form, phai-data, phai-editor...) |
| D:\Project.Rust\phai-sql | phai-sql: Phai's database engine (SQLite files, SQLCipher encryption, a MySQL server) |
| D:\Project.Rust\phai-database-studio | Phai Database Studio: design and look into phai-sql files and MySQL / PostgreSQL servers, as SSMS does (made with Studio) |
| D:\Project.Rust\phai-os | Phai OS (Alpine + Rust), two editions: server/ (later home of Phai AI and Phai Security) and desktop/ (one install, everything, in Thai: "anything") |
| D:\Project.Rust\phai-desk | Phai Desk: remote support and IT assets (Rust agent, console made with Studio) |
| D:\Project.NET\phai-suite | Phai Suite: a server plus all Phai programs, installed in one go |
| D:\Project.Rust\phai-browser | **Phai Browser**: Phai's web browser, a Rust shell designed in Studio on Servo with Phai's patches (Thai numbers, @counter-style); its engine is Phai Web Runtime, which Studio's browser control uses |
| Phai ERP (phai-erp.monrak.net) | Thai ERP on the web (PHP), MIT |

This section and the ones above are the same in every Phai repository; keep them alike.
