# Phai Studio on Linux: the plan

Every Phai app is built for Windows and Linux from the same source, and what is bound to Win32 lives only in
phai-ui's backends. The programs Studio makes already meet this: forms and phai-ui run on both. Studio itself does
not meet it yet. This page says how it gets there.

## Where it stood (counted 2026-12-16, before step 1)

- `apps/studio/src`: 71 files, 53,108 lines.
  - 5,241 lines call Win32 directly (`Win32::`, `wm::`, `Gdi::`, `win::`).
  - The most are in: main.rs 901, canvas.rs 325, props.rs 245, themeedit.rs 217, explorer.rs 181,
    repdesign.rs 178, iconedit.rs 155, options.rs 154, newproj.rs 152, designer.rs 150, bottom.rs 148.
- Studio's own windows are drawn in code, not designed as forms. One `.phf` (php_convert) is the exception.
- The crates below the IDE are Studio's libraries: phai-form, phai-surface, phai-editor, phai-data, phai-theme,
  phai-icon, phai-image, phai-layout. They are portable, or nearly so.
- `windows` is an unconditional dependency, so `cargo check --target x86_64-unknown-linux-musl` stops in the
  `windows` crate itself (DB Studio hit the same wall: windows-future 0.3.2).
- phai-data builds for musl without TLS: a connection that asks for TLS is refused with words. phai-tls takes its
  place when phai-tls's certificate is whole.

## Step 1 is done (2026-12-17)

- `cargo check --target x86_64-unknown-linux-musl -p phai-studio` passes, and the build links with `rust-lld` (ELF, static).
  Windows builds as before, its tests pass, and the IDE opens.
- `main.rs` holds the command-line modes and what they share; the IDE (its windows) is `ide.rs`, built on Windows only.
- `host/` holds what is not a screen: settings, quiet processes, ending a process tree, a process ended with Studio,
  the console, git, opening a link or folder, the clipboard's words. Each has a Windows side and a Linux side.
- phai-form builds on Linux (its `live` and `report` stay on Windows until phai-ui's report is portable).
- On Linux, `--gen`, `gen`, `--gen --check`, `check`, `linux`, `web`, `--words` and `--program-words` run. On Alpine,
  `--gen` writes the same bytes as Windows: 11 Windows forms and 14 Phai OS forms.
- Still on Windows only: every window of the IDE, building and running from the IDE, the folder picker, the debugger
  (phai-debug) and the code editor (phai-editor). HANDOFF lists them.

## Step 2 is under way (2026-12-17)

These of Studio's own windows are forms now, the same on Windows and Linux, and their GDI code is gone:

| Window | Form | Its code | On Linux |
|---|---|---|---|
| About | about.phf | about.rs | opens from the start window, or `phai-studio --about` |
| Start window | start_window.phf | start_window.rs | what `phai-studio` opens first |
| Tools > Options | options.phf | options.rs | opens from the start window's Options... link; OK saves the settings |
| File > New Project | new_project.phf | new_project.rs | opens from the start window's New Project; Next asks for a folder and makes the project there |
| Add Connection | add_connection.phf | add_connection.rs | `phai-studio --connect N` opens it alone (Server Explorer, which keeps what it answers, waits for the IDE) |

- Windows: Help > About, File > Start Window and Tools > Options open the forms over the IDE, with the same words
  and look (pictured before and after). The tabs' ticks on Options' Other Windows page are in two columns now, as
  13 rows did not fit the window.
- Linux: the start window is the program's window; About, Options and New Project open over it. New Project makes
  the project in the folder chosen and says where; opening it, and the start window's other choices (a recent
  project, Clone, Open), need the IDE and say so.
- New Project's list of templates is phai-ui's ListView with pictures in groups (`set_picture_size`,
  `items_add_with_picture`, `groups_add`), the same API and the same row numbers on both systems.
- Pictures on Linux: `PHAI_PICTURE=out.png PHAI_PICTURE_CLICK=new_project,NewProject.next phai-studio` clicks New
  Project in the start window, then Next in the window it opens (`Form.id`), and draws each window.
- Add Connection's cards are panels of class `card` that take a Click (their badges and words too), and the one
  chosen is given the class `card primary` (`set_class`, the same on both systems): its frame is the theme's
  (`panel.card.intent` in the standard theme and in `phai:os`), not a property.
- A row of a list, grid or tree double-clicked is heard on Linux (its DoubleClick): New Project's template goes on,
  the start window's recent project opens.
- A label's own BackColor, ForeColor and TextAlign are drawn on Linux (`win::set_own_style`, `set_back_color`,
  `props::text_align`): Add Connection's badges in their colours. Other kinds keep the theme's colours on Linux for
  now, as a pane's light colour made for Windows' light theme could not be read under Phai OS's dark look.
- Cards take the keyboard on both systems: a panel the program hears a Click of (and not its keys) is reached by
  Tab, Space clicks it, the arrows choose the card beside it, and it is marked while it has the keyboard. On
  Windows the chosen card is tinted by the theme (`panel.card.intent`), and a label on a panel shows the panel
  through it. `PHAI_PICTURE_KEYS=tab,right` presses keys before a picture on Linux.
- Still GDI, in this order: Output (bottom.rs), then Search, Git, Debug, Crates and the dialogs. Output is one tab of
  the bottom panel's 16, its controls used by the IDE as window handles (`bottom.errors`...): it moves as a form
  the panel holds (a UserControl made with `create_in`) with Output's lines, its "Show output from" and its
  clearing in the form's code, the panel's other tabs staying GDI until each moves.

## The way: Studio is made with Studio

The IDE is not given a second, Linux-only skin. Each of its windows becomes what every Phai program is: a form
(`.phf`) drawn by phai-ui and phai-surface, with its code answering events. The steps:

1. **It compiles everywhere.** The `windows` dependency becomes `cfg(windows)`, and every direct call goes behind a
   module of Studio's own (`apps/studio/src/host/`) with a Windows side and a Linux side:
   - files and folders
   - processes: cargo, git, the program being run
   - the clipboard
   - settings
   - opening a link or a folder

   What phai-ui already has (sys::clipboard*, single_instance, drag, dialogs) is used, and what it lacks is added
   to phai-ui once, for everyone. Done when `cargo check --target x86_64-unknown-linux-musl -p phai-studio` passes
   and Windows still builds and passes its tests. A window still drawn with GDI is behind `cfg(windows)` at this
   step.
2. **Small windows first, as forms.** Each one is redrawn as a `.phf` designed in Studio and run by phai-ui on both
   systems. The tool windows go first, then the dialogs:
   - tool windows: Output (bottom.rs), Search, Git, Debug, Crates, About, Start, Options, New Project, the
     connection dialog
   - dialogs: column editor, key map, colour tray, menu designer, tool designer

   Each window that moves deletes its GDI code.
3. **The panes.** Toolbox, Properties, Explorer and the docking frame move to phai-surface. Its list, tree, grid,
   ribbon and docking parts are already used by Phai OS forms, and they grow where Studio needs more.
4. **The design surface.** The form canvas (canvas.rs, designer.rs) and the report designer (repdesign.rs) draw
   through phai-surface's painter in place of GDI: selection handles, snap lines, rulers, zoom. The theme and icon
   editors (themeedit.rs, iconedit.rs) follow.
5. **main.rs.** What is left is the frame: menus, toolbars, tabs, status bar, commands. It becomes a form with a
   ribbon or menu bar from phai-form, and the command table stays as it is.
6. **Release on both.** CI builds the Windows installer and a Linux build (x86-64 and ARM64, musl, `rust-lld`). Every
   release ships both, and a release that builds for one alone is not finished.

## Order and checks

- DB Studio goes through step 1 first. It is smaller (8 files), and it proves the phai-ui pieces Studio will use.
- Each step lands in its own commits.
  - Windows keeps working the whole way, with its tests and a picture of each moved window before and after.
  - The Linux build is checked at every step.
  - From step 2 on, each moved window is opened on Linux, on Phai Desktop in QEMU or on Alpine-Phai, and pictured.
- What is still Windows-only is listed in HANDOFF until the list is empty.
