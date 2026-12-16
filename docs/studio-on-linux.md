# Phai Studio on Linux: the plan

Every Phai app is built for Windows and Linux from the same source, and what is bound to Win32 lives only in
phai-ui's backends. The programs Studio makes already meet this: forms and phai-ui run on both. Studio itself does
not meet it yet. This page says how it gets there.

## Where it stands (counted 2026-12-16)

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
