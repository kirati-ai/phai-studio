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
| Output (a tab of the bottom panel) | output.phf | output.rs | `phai-studio --output [FILE]` opens it alone, FILE's lines coming in as a build's; `--output-test N` |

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
- Output is a user control (`user_control = true`) the bottom panel holds: `OutputUi::create_in` on Windows; the
  panel's other 15 tabs are still GDI. Its lines are kept in output.rs (`Lines`, shared with the panel, which the
  IDE writes to as before: `add_line`, `add_line_from`, `clear_output`, `last_lines`), at most 20,000, a line at
  most 4,000 letters; what is new reaches the box in one piece each 50 ms (its timer), and the box is filled
  again only when it holds half as many again as are kept, so 100,000 lines cost what they are (433 ms on
  Windows, where the GDI box took 6.6 s and stopped at 32,767 letters). Its own row: Show output from, Go to,
  Copy all, Clear all. A line that names a file (`src/main.rs:4:13`, `file.cs(27,3)`, a path with spaces or
  Thai) opens there on a double-click or Go to, read from the project's folder and those above it; a line that
  names none, or a file not there, says so.
- phai-ui grew for it, the same on both systems: `append_text` costs the words added (Windows asks the box's
  length, and lifts Windows' 32,767-letter limit for what the program adds; Linux adds in place), Linux's text
  area takes `props::word_wrap(h, false)` (phai-surface's `Edit::nowrap`: its lines found without measuring,
  only those in view measured, scrolled sideways to the caret as Windows' box is) and `scroll_to_caret`, and a
  text box double-clicked is its DoubleClick on Linux too (the Linux writer wires `double_click` of an edit or
  text area). `PHAI_PICTURE_WAIT=ms` lets a Linux program's timers run before its picture; `PHAI_OUTPUT_GO=K`
  opens Output's line K (Windows: a double-click sent as the mouse sends it).
- A text area whose lines do not wrap (Output, word_wrap = false) has a sideways bar on Linux, under its lines,
  when a line in view is wider than it: its thumb as long as the box is of the widest line in view, a click beside
  the thumb moving the view a box's width (clicks there are not the box's DoubleClick), the wheel sideways moving it
  along, the caret staying; a key, or words the program adds or sets, give the view back to the caret. Only the
  lines in view are measured, so 100,000 lines cost what a page does (pictured: shots/log-sideways-linux.png).
  The thumb is not dragged yet.
- Output's gaps on Linux: no Cascadia Mono (the theme's font).
  It opens alone (`--output`) until the bottom panel is a form on Linux too.
- A form can be held in a panel of another window on Linux, as on Windows: a user control's `create_in(parent,
  id, events)` (with `with` and `notify_parent`), written by Studio for Linux too. Its controls are its own - their
  ids under its name (`pane/text`), so the same ids in the window are other controls - drawn in the panel, kept to
  its edges as designed, resized with it, cut at its edges, hidden with it; its clicks, timers and message boxes
  are the window's; `close()` takes it out and lets go of all it had; a form in a panel of a held form works too.
  `OutputUi::create_in` is there for the bottom panel when it moves (pictured from phai-ui's test on Alpine-Phai:
  shots/held-form-in-panel-linux.png).
- A picture's wait (`PHAI_PICTURE_WAIT=ms`) is the program's time, not the machine's: its timers tick as often as
  they would in `ms` (a 50 ms timer in 100 ms: twice), however slowly the machine runs. Before, it was the machine's
  clock, and on Alpine-Phai one sleep of 10 ms could take 100 ms or more: the wait ended before Output's 50 ms timer
  had ticked once, and the picture showed an empty box and no message (2 of 8 runs at 100 ms; after: 12 of 12 the same).
- Search (Ctrl+Q, search.phf), Git Changes (git_changes.phf) and Manage Crates (crates.phf) are forms, the same
  on both systems, each a window over the IDE as before; their GDI code is gone (gitpane.rs, the old search and
  crates windows). Each opens alone on Linux: `phai-studio --search [WORDS]`, `--git [FOLDER]`, `--crates [FOLDER]`.
  Git and Cargo and crates.io are asked on a thread of their own, the answer back by `begin_invoke`, so a status of
  10,000 files (shown 1.2 s after the window opened), a slow network or a long diff leave the window drawn; the
  window closed meanwhile lets the answer go. Git reads `status -z` (a Thai path as written, not quoted), takes
  paths for Stage and Unstage on its input (any number of them), the message on its input, and never asks for a
  password (GIT_TERMINAL_PROMPT=0). A text box's KeyDown is heard on Linux (`form::on_key`, Windows' key codes,
  `set_handled` keeps the key): Search's Up and Down move the list's choice from the box.
- A grid's Edit Columns... (Grid Columns, grid_columns.phf; coledit.rs gone) and its Format Rules (format_rules.phf,
  which was phai-ui's ask_lines, Windows' alone) are forms. Linux opens them alone: `phai-studio --grid-columns
  FORM.phf [N]` (grid N of the form, its first when none is named); OK writes the columns into the form and its code
  again, as the IDE does. A button's icon is its `glyph` (NEW, DELETE, UP, DOWN, REFRESH: phai_ui::glyph), the
  same property on both systems: Segoe's glyph on Windows, Studio's colour icon of that meaning on Linux. The Field
  name and Display format boxes are typed in on both systems (an `editable` combo).
- Tools > Keyboard Shortcuts (keymap.phf; its GDI window in keymap.rs gone) is a form: the same search, list, keys
  box (its KeyDown, the key kept from the box), Assign, Remove and Reset All; what is assigned is kept at once. Linux
  opens it alone, `phai-studio --keymap [FILE]`, over the commands read from FILE (a line each: id, name, where,
  keys, by tabs) until the IDE's menus are a form. `PHAI_KEYMAP_KEYS=Ctrl+Shift+K` presses keys in the box as it
  opens (`PHAI_KEYMAP_ASSIGN=1` assigns them to the first command) for a picture.
- Still GDI, in this order: the bottom panel's other tabs (Errors, Find Symbol Results, Locals, Call Stack,
  Query Results, Watch, Tests, Immediate, Diagnostic Tools, Breakpoints, Threads, Memory, Disassembly, Code
  Coverage, Terminal), Debug's two windows (dbgwin.rs: Modules, and the Exception Helper under the line a program
  stopped at - they move with the debugger, which is Windows' alone today), Windows' Find in Files (phai-ui's
  ask_fields, with its References list in the bottom panel; its search is find_results.rs's, as Linux's is) and the
  dialogs. Each tab moves as Output did: a form the
  panel holds, its data in the form's code.

## The code editor on Linux (2026-12-17)

phai-editor runs on a drawn form with the same calls as on Windows, so a program's code edits in it on both systems
and DB Studio's SQL boxes have their colours and words on Linux.

- **One editor, its core shared.** What the editor decides is in `state.rs`: the buffer and carets (`Model`), the
  rows shown and folds, the keys (`Core::plain_key`, `Core::vs_key`), typing (`Core::type_str`: Backspace's pairs,
  Tab's snippets and indents, brackets with their closers), copy and paste of whole lines, the bracket by the caret,
  the colours of each kind of word. Windows' window (view.rs) and the drawn control (view_os.rs) both call it; Windows
  behaves as before (its 63 tests pass; before and after pictures).
- **The drawn control.** view_os.rs's `Editor` is a phai-surface `Own`: a text area drawn and driven by a library of
  its own (`Live::owned`, a shared handle, so the copy of `Live` made each frame never copies a file). phai-surface
  draws it in the `textarea`'s place and its list of words over everything; phai-ui's drawn loop gives it the pointer
  (a press, a second for a word, a third for the line, a drag, the wheel) and every key while it has the keyboard
  (Tab too, Ctrl+C / X / V through the clipboard), after the program's KeyDown. `TextBox`'s `text`, `set_text`,
  `select`, `selection_start`, `selected_text` and `paste_text` reach it (`phai_ui::os::own`).
- **On Linux `phai_editor::view` is the drawn one**, with Windows' names: `attach` (in place of `create`),
  `set_language`, `set_framed`, `set_words`, `set_members`, `word`, `set_comment`, `change_case`, `text`,
  `selected_text`, `insert_text`, `undo_redo`, `caret_position`, `go_to`, `find_text`, `zoom`, `version`,
  `set_font_size`. On Windows it is `phai_editor::drawn`, with the `drawn` feature (its tests, a drawn window).
- **The form writer.** A `textarea` with a `language` is the code editor on Linux too:
  `phai_editor::view::attach(id, ""); phai_editor::view::set_language(id, ...)` (phai-form web.rs, test
  `a_code_editor_on_linux`).
- What it does: colours by language, line numbers, the caret's line, selection, a bracket and its match, undo and
  redo, the keys Windows' has (Visual Studio's too), find (Ctrl+F, F3, Shift+F3: the hits marked and counted),
  the word list with its guide beside it (Ctrl+Space, a word begun, `table.`), folding (the box in the margin),
  Ctrl+/ comments, zoom (Ctrl+= and Ctrl+-, Ctrl+wheel). Thai: the caret steps by whole clusters, a click never
  lands inside one.
- Measured (debug build, `drawn::tests::a_big_file_draws_only_what_is_in_view`): 100,000 lines opened and drawn in
  810 ms, a letter typed and drawn 30 ms, a wheel turn and drawn 4.4 ms; a line of 50,000 letters (Thai and Latin)
  drawn at its start and its end and clicked 56 ms; a paste of the whole file is one step back.
- Not yet on Linux: Find's Replace, word wrap, the language server (its process is Windows' today), breakpoints and
  the debugger's marks, code lenses, the grey suggestion, sticky scroll and the scroll map, carets added with the
  mouse.

## The design surface and the Form Designer on Linux (2026-12-17)

Step 4 begun: a form is designed on Linux. `phai-studio FORM.phf` (or `--design [FORM.phf]`, on Windows too) opens
the Form Designer, itself a form (`form_designer.phf`, its code `form_designer.rs`): the Toolbox on the left (Windows'
groups and tools, Thai first, searched), the design surface in the middle, Properties on the right.

| Part | File | What it is |
|---|---|---|
| Decisions | design.rs | the same on every system, lifted from canvas.rs and ide.rs: handles, snapping (grid, snaplines), create, move, size, band, keys, clipboard, steps back (only what changed, at most 10,000) |
| Drawing | design_view.rs | the form drawn through phai-surface's painter as its program draws it (the look's window colour), zoom 50-400 %, and Studio's layer: grid, snaplines, handles, band, rulers, the component tray; a kind phai-surface does not draw yet: its name in a frame |
| Properties | design_props.rs | the rows of what is chosen (typed, chosen from a list, a colour), set as the IDE's apply_one sets them |
| The control | design_surface.rs | the surface as phai-surface's `Own` (press, drag, let go, keys, wheel, clipboard; its text is the `.phf`), held in the form's `surface` text area on Linux; Save writes the `.phf`, then its code as `--gen` does |
| Tools | tools.rs | the Toolbox's names and groups, shared with Windows' Toolbox pane |

- phai-surface's `Own` grew `release_did` (what a let go did), and phai-ui's drawn loop tells the program when a
  drag or a let go changed its control (the surface: a control moved or drawn, Properties ask again).
- Checked on Alpine-Phai: a form opened, a Button drawn from the Toolbox, moved, sized by its corner, its Text set to
  บันทึก in Properties, saved: the `.phf` (336 bytes) and `_ui.rs` (18,604 bytes) are byte for byte what the same steps
  write on Windows, and Windows' `--gen --check` (the IDE's own writer and options) finds them up to date.
  `PHAI_DESIGN_STEPS` takes a person's steps for such checks and pictures (`tool button; press 24 48; release; ...;
  save`, places in the form's pixels; `PHAI_DESIGN_PROP=text` shows that row in Properties).
- On Windows the Form Designer opens too (`--design`), its middle the form's words; the IDE keeps its own canvas
  until the drawn one is pictured equal to it.
- A tool is dragged from the Toolbox onto the surface (the Form Designer's and the main window's): where it would
  land is shown as it goes over (its default size, its corner at the pointer, on the grid, kept on the form), and let
  go there its control is put there and chosen, one step to undo; a click that shakes a little is still a click (it
  chooses the tool, which is then drawn or clicked on the form as before). phai-ui's drawn loop drags a list's row
  onto a text area of a library's own (`Own::drop_over`, `drop_left`, `dropped`, with the row's words) once the
  pointer has moved 5 pixels, only in a window that has such a control; the list keeps its choice meanwhile.
  `PHAI_DESIGN_STEPS` takes `over button 40 40` and `drop button 40 40` for pictures.
- Properties' drop-down takes words typed (frame.phf's and form_designer.phf's `choices` are `editable`, Windows'
  DropDown): letters, Backspace and Ctrl+V change its words, Enter gives them to the row as a choice from its list
  does; the row's value shows in it when the row is chosen. phai-surface's `Combo` grew `editable` and `words`, phai-ui
  `props::editable` (written by Studio for an `editable` combo on Linux), the same `text`/`set_text` on both systems.
  `PHAI_PICTURE_KEYS` takes `backspace` too, and `PHAI_PICTURE_FOCUS=id` gives a control the keyboard before them.
- Not yet: the report designer (repdesign.rs); a menu designer and the tab order view on the surface; colour picking
  by a dialog.

## The main window on Linux (2026-12-17)

Step 5 begun: `phai-studio FOLDER` (or a `.phj`, a `Cargo.toml`, a file in the project) opens Phai Studio's main
window on Linux, itself a form (`frame.phf`, its code `frame.rs`); with nothing named it opens empty, the start
window over it, as Windows' IDE does.

| Part | File | What it is |
|---|---|---|
| The commands | commands.rs | the IDE's command ids, toolbars and Format list, moved out of ide.rs (Windows uses them from there), and `menu_tree`: the menus as Windows' `build_menu` makes them (File ... Help, Thai first, the keys of Keyboard Shortcuts), for the drawn menu bar; `runs_on_linux` names the commands that run there (the rest are greyed) |
| The frame | frame.phf, frame.rs | the menu bar and toolbar from the command table, the document tabs over the design surface or the code editor, the Toolbox on the left, Explorer and Properties on the right, Output in the bottom panel, the status bar; `command(id)` runs a command as ide.rs's does |
| The project | workspace.rs | the same on every system: the project found from what is named, Explorer's files (folders first, `target` and dot folders left out, at most 20,000), the first file to open, the documents (twins told apart by folder, changes marked, a file changed on disk seen) |
| Builds | cargo.rs | `run_job_to` / `run_to`: a build or a run told to a `Sink` (Windows' IDE: its window's messages, as before; Linux: the window's thread by `begin_invoke`) |
| The panes | form_designer.rs `Panes` | the Toolbox and Properties, the same code for the Form Designer and the main window |

- The toolbar is the Standard and Layout bars on one row; each band's grip (`:`) dragged down puts it on a row of its
  own, dragged up puts it back (phai-ui `menu::set_band_on_own_row`, `BAND` markers in a toolbar's list). A row too
  narrow for its tools folds the rest behind a » at its right, whose menu lists them (phai-surface `fold_tools`).
- Tabs of class `documents` are a browser's row, each its × (phai-ui: the form hears `tabclose`,
  `TabControl::closing_tab`), the + after them `tabnew` (a new form); `TabControl::set_tabs` gives a tab control its
  tabs anew (Windows too).
- A split docked smaller or larger than designed (two toolbar rows over it) takes the controls in its panes with it
  as their anchors say, a split in a split moved once (phai-ui); a collapsed pane's controls are not drawn
  (phai-surface). An `Invoker` made inside work handed to the window (a command from a menu that starts a build) is
  the window's: the build's end comes back (phai-ui invoke).
- Build, Rebuild, Clean, Analyse, Run Tests, Start (F5, built then run, its output in Output), Stop, Cancel Build,
  Debug/Release, the platform (Linux, Linux ARM64, Windows GNU) and Build for All Platforms run there. A computer
  without Rust: Output says so. Another computer's target not added: Output says which `rustup target add` it needs
  (nothing is downloaded).
- What if: a file changed on disk while open (read again, or asked when it has changes here; gone: kept, Save writes
  it again); closing a tab or the window with changes (asked once, the names listed); two files of one name (the
  tab says its folder); thousands of files (Explorer stops at 20,000 and says how many it left out); Thai folder
  names; a window too narrow (the »); line ends of a file from Windows kept as they were.
- Checked on Alpine-Phai (no Rust there): a copy of `sample` in `/root/งาน ไผ่/` opened (Thai and English), its main
  form in the designer, `main_window.rs` in the editor, Explorer listing the files, Build from the menu saying Rust
  is missing, the Layout bar on a row of its own, the Toolbox and Output hidden from View, About over it.
  `PHAI_FRAME_OPEN=a.rs,b.phf`, `PHAI_FRAME_COMMANDS=140,...` and `PHAI_FRAME_ROWS=layout` set it up for pictures.
- Each code file's tab keeps its own editor (`Doc::editor`, a phai-surface `Owned` handle; phai-ui
  `own::owned` / `own::attach_owned` put the same control back in the text area): undo, the caret, the choice and
  the scroll are as they were left when the tab is chosen again. A file changed on disk and read again keeps its editor
  too: what was read is one step to undo, the caret where it was (or the end of a file now shorter, never inside a
  Thai letter).
- The bottom panel is a row of tabs over held forms: Error List, Output, Find Results (`bottom_tabs`, its pages
  `errors_pane`, `bottom`, `found_pane` in frame.phf). The Error List is a form (error_list.phf, its code
  error_list.rs), held as Output is: a build's messages (Cargo's JSON, now with each message's code, E0425) are its
  rows, Kind, Code, Description, File, Line; Entire Solution / Current Document / Open Documents and the Errors and
  Warnings ticks (kept in the settings as Windows' are) choose what shows, errors first, then by file and line; a
  double-click or Enter opens the file at the line (said when it is gone); F8 and Shift+F8 step through the rows that
  name a file, the list's choice following. A build begun empties it, a build ended with messages shows it (unless
  Options says not). Its rows and their order are the same code as Windows' GDI list (`error_list::rows`, `cells`,
  `step`), which keeps its own window there; 100,000 warnings are sorted in 0.1 s, the list shows the first 10,000
  and says how many more. View > Error List and View > Output choose the tab. `PHAI_FRAME_BUILT=FILE` takes FILE's
  lines as a build's Cargo JSON (pictures on a computer without Rust).
- Find in Files (Ctrl+Shift+F) is the bottom panel's Find Results tab, a form (find_results.phf, find_results.rs):
  its box takes the words (those chosen in the editor, on one line, come with it), Match case, Find All; the
  project's `.rs .phf .toml .md .html .phs .css .js .sql .txt .json` files are read on a thread of their own, the
  rows coming back by `begin_invoke` (a second search begun meanwhile wins; the window closed lets the answer go):
  File, Line, its code. `target` and dot folders are passed by, a link to a folder is not followed (no loop), a file
  over 16 MB or not UTF-8 is skipped; at most 5,000 places are listed and the rest counted ("3 more not listed"),
  1,000 places in each of 200 files in 0.3 s. Thai words in Thai folders are found; a double-click or Enter opens the
  file at the place (its column counted as the editor counts, UTF-16). Windows' Find in Files and Find All
  References search with the same code (`find_results::find_upto`).
- Not yet on Linux (greyed): the debugger, the menu/report/icon/theme designers, Server Explorer, the web and phone
  builds, Publish, window layouts, Go to Definition and the language server.

## Installing Phai Studio and Rust (2026-12-17)

One download per system, made by `apps/setup/examples` from the same build; nothing of Rust is carried
(docs/decisions.md, 2026-12-17). When there is no cargo, the installer installs Rust first, downloaded as it
runs, then Studio:

| Download | Rust first, when there is no cargo |
|---|---|
| `PhaiStudio-VERSION-setup.exe` | Windows' own curl fetches rustup-init and its `.sha256` from static.rust-lang.org, certutil checks the SHA-256, rustup-init runs (`-y --profile minimal --default-toolchain` the version Studio is built with, `rustc -V` when packed). Microsoft's linker looked for (vswhere, then `VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe`): missing, the box "Microsoft C++ Build Tools" is ticked, and Microsoft's installer is fetched from Microsoft and run for the C++ tools alone. Quiet: `/S [/D=dir] [/NOSHORTCUTS] [/NOREG] [/NORUST] [/BUILDTOOLS]`. |
| `phai-studio-VERSION-linux-x86_64.tar.gz` + `sh install.sh` | as root the distribution's package (`apk add rust cargo`, `apt-get install rustc cargo`, `dnf install rust cargo`), else rustup minimal into the home (its SHA-256 checked); none (no network): Studio installed all the same, exit 3 and the command to run later. Then Studio into `~/.local/share/phai-studio` (root: `/opt/phai-studio`), a launcher in `~/.local/bin` (root: `/usr/local/bin`), the menu entry and icon; `installed.txt` lists what it put there and the folders it made, `--uninstall` takes away only that (`--with-rust` the Rust it installed too). Written beside its place first (`.part`) and moved in; stopped midway, nothing half is left; the disk's room checked first. |

- **Tests**: `sh apps/setup/linux/install_test.sh` (stand-ins for id, apk, apt-get, dnf, curl, rustup-init, rustc,
  df; a home with a space and Thai): 33 cases under Git Bash's sh and busybox's ash on Alpine-Phai; phai-setup's
  `rust_is_fetched_from_rust_lang_and_checked` (the command lines, certutil's SHA-256 of "abc").
- **Found and fixed**: since phai-ui's merge the Windows setup packed seven library folders by name, so phai-ui's
  own path crates (phai-gzip, phai-image, phai-surface, phai-os's phai-display...) were missing and a project made by
  an installed Studio did not build. The packagers now pack every crate the libraries take by path, side by side,
  each Cargo.toml standing alone (`apps/setup/examples/common/libs.rs`, test `the_packed_libraries_stand_alone`).
  What such a crate reads from above its own folder (phai-wayland's build.rs: phai-os's `desktop/protocol`;
  phai-display: 200 files of phai-os's `assets/`; phai-install: `roles/`) is packed into it under `brought/` and the
  string naming it written to name the copy; the test finds none left reaching out. phai-ui's `license::TEXT` read
  `../../../LICENSES/...` and reads the crate's own LICENSE. An uninstaller took away Windows' entry, shortcuts and
  file types by the program's name, so removing a second copy (`/NOREG`) removed the registration of the one Windows
  knows; it now leaves them when the entry names another folder (`registered_here`). `PHAI_SETUP_TRACE=FILE` writes
  each step of a setup. From Git Bash a setup's `/S` reaches it as `S:/` unless `MSYS2_ARG_CONV_EXCL='*'` is set
  where it starts (inside `env -i` too): the setup then shows its window and seems to hang.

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
