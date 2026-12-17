//! The IDE's commands, the same on every system: each command's id (the menus', the toolbars', the key map's,
//! Search's), the Standard, Debug and Layout bars, and the menu bar as data (docs/studio-on-linux.md, step 5).
//! Lifted from ide.rs, which used them in place: Windows' IDE builds its Win32 menu from them as before, and
//! Linux's main window (frame.rs) gives the same menus and bars to phai-ui's drawn window. A command runs through
//! `command(id)` on both.

#![cfg_attr(windows, allow(dead_code))]

use std::path::PathBuf;

use phai_ui::glyph;
use phai_ui::text::{t, tf};

pub const ID_NEW: i32 = 100;
pub const ID_OPEN: i32 = 101;
pub const ID_SAVE: i32 = 102;
pub const ID_SAVE_AS: i32 = 103;
pub const ID_EXIT: i32 = 104;
pub const ID_UNDO: i32 = 110;
pub const ID_REDO: i32 = 111;
pub const ID_DELETE: i32 = 112;
pub const ID_PREVIEW: i32 = 120;
pub const ID_LIGHT: i32 = 121;
pub const ID_DARK: i32 = 122;
pub const ID_THAI: i32 = 123;
pub const ID_ENGLISH: i32 = 124;
pub const ID_LANG: i32 = 125;
pub const ID_THEME_TOGGLE: i32 = 126;
/// View: a form for Phai OS shown in its own words (Thai), and in the next language it has a table for.
pub const ID_FORM_OWN_WORDS: i32 = 127;
pub const ID_FORM_NEXT_LANGUAGE: i32 = 128;
pub const ID_NEW_PROJECT: i32 = 105;
pub const ID_BUILD: i32 = 140;
pub const ID_RUN: i32 = 141;
pub const ID_STOP: i32 = 142;
pub const ID_CLOSE: i32 = 106;
pub const ID_DEBUG: i32 = 143;
pub const ID_VIEW_TOOLBOX: i32 = 180;
pub const ID_VIEW_EXPLORER: i32 = 181;
pub const ID_VIEW_PROPS: i32 = 182;
pub const ID_VIEW_OUTPUT: i32 = 183;
pub const ID_SPLIT_SIDE: i32 = 207;
pub const ID_SPLIT_BOTTOM: i32 = 208;
pub const ID_SPLIT_TOOLBOX: i32 = 209;
/// The Debug / Release box on the Standard bar.
pub const ID_CONFIG: i32 = 210;
pub const ID_SAVE_ALL: i32 = 211;
pub const ID_NAV_BACK: i32 = 212;
pub const ID_VIEW_CODE: i32 = 2500;
pub const ID_VIEW_DESIGNER: i32 = 2501;
pub const ID_RESTART: i32 = 2502;
pub const ID_CANCEL_BUILD: i32 = 2503;
pub const ID_NEXT_DOC: i32 = 2504;
pub const ID_PREV_DOC: i32 = 2505;
pub const ID_ERROR_LIST: i32 = 2506;
pub const ID_SHOW_PROPS: i32 = 2507;
pub const ID_SHOW_EXPLORER: i32 = 2508;
pub const ID_SHOW_TOOLBOX: i32 = 2509;
pub const ID_SHOW_OUTPUT: i32 = 2510;
pub const ID_COMMENT_ON: i32 = 2511;
pub const ID_COMMENT_OFF: i32 = 2512;
pub const ID_UPPER: i32 = 2513;
pub const ID_LOWER: i32 = 2514;
pub const ID_NAV_FORWARD: i32 = 213;
pub const ID_LAYOUT_BAR: i32 = 214;
/// The tray the toolbars lie in, each with a grip to drag it.
pub const ID_REBAR: i32 = 215;
pub const ID_BUILD_ALL: i32 = 216;
pub const ID_REBUILD_ALL: i32 = 217;
pub const ID_CLEAN_ALL: i32 = 218;
pub const ID_ANALYSE_ALL: i32 = 219;
pub const ID_REBUILD: i32 = 220;
pub const ID_CLEAN: i32 = 221;
pub const ID_ANALYSE: i32 = 222;
/// Start Without Debugging (Ctrl+F5) - the same as Start, Phai having no debugger yet.
pub const ID_RUN_NODEBUG: i32 = 223;
/// The ▾ at the end of each bar: Add or Remove Buttons.
pub const ID_CUSTOM_STD: i32 = 224;
pub const ID_CUSTOM_LAYOUT: i32 = 225;
pub const ID_STEP_OVER: i32 = 226;
pub const ID_STEP_INTO: i32 = 227;
pub const ID_STEP_OUT: i32 = 228;
pub const ID_TOGGLE_BP: i32 = 229;
pub const ID_CLEAR_BPS: i32 = 230;
pub const ID_BREAK_ALL: i32 = 231;
pub const ID_DEBUG_BAR: i32 = 232;
pub const ID_VIEW_SERVERS: i32 = 233;
pub const ID_ADD_CONNECTION: i32 = 234;
pub const ID_NEW_QUERY: i32 = 235;
pub const ID_EXECUTE: i32 = 236;
/// Data > Format Query: the query in front laid out a clause a line.
pub const ID_FORMAT_QUERY: i32 = 199;
pub const ID_ADD_WATCH: i32 = 237;
pub const ID_BP_CONDITION: i32 = 238;
/// `--design`: opens the Table Designer once the loop runs.
pub const ID_DESIGN_TEST: i32 = 239;
pub const ID_PUBLISH: i32 = 240;
pub const ID_NEXT_ERROR: i32 = 241;
pub const ID_PREV_ERROR: i32 = 242;
pub const ID_MOVE_UP: i32 = 243;
pub const ID_MOVE_DOWN: i32 = 244;
pub const ID_PEEK: i32 = 245;
pub const ID_FORMAT_DOC: i32 = 246;
/// Ctrl+K pressed: the next key finishes a chord (Ctrl+K, Ctrl+D). Does nothing alone.
pub const ID_CHORD: i32 = 247;
/// A chord's second key that finishes none: the status line cleared.
pub const ID_CHORD_END: i32 = 248;
pub const ID_FIND_IN_FILES: i32 = 249;
pub const ID_TASK_LIST: i32 = 250;
pub const ID_PARAM_INFO: i32 = 251;
pub const ID_QUICK_ACTIONS: i32 = 252;
pub const ID_RUN_TESTS: i32 = 253;
pub const ID_RUN_ALL_TESTS: i32 = 254;
pub const ID_GIT_CHANGES: i32 = 255;
pub const ID_START_WINDOW: i32 = 256;
pub const ID_VIEW_OUTLINE: i32 = 257;
pub const ID_FOLD: i32 = 258;
pub const ID_FOLD_ALL: i32 = 259;
pub const ID_SPLIT: i32 = 260;
pub const ID_BATCH_BUILD: i32 = 261;
pub const ID_NEW_WINDOW: i32 = 262;
pub const ID_CLOSE_PEEK: i32 = 263;
pub const ID_GO_TO_ALL: i32 = 264;
pub const ID_BM_TOGGLE: i32 = 265;
pub const ID_BM_NEXT: i32 = 266;
pub const ID_BM_PREV: i32 = 267;
pub const ID_BM_CLEAR: i32 = 268;
pub const ID_PROJECT_PROPS: i32 = 269;
pub const ID_MANAGE_CRATES: i32 = 270;
pub const ID_SNIPPET: i32 = 271;
pub const ID_CALLS: i32 = 272;
pub const ID_IMMEDIATE: i32 = 273;
pub const ID_DIAG_TOOLS: i32 = 274;
pub const ID_ATTACH: i32 = 275;
pub const ID_DETACH: i32 = 276;
pub const ID_BREAKPOINTS_WIN: i32 = 277;
pub const ID_THREADS_WIN: i32 = 278;
pub const ID_EXCEPTIONS: i32 = 279;
pub const ID_GIT_HISTORY: i32 = 280;
pub const ID_GIT_BLAME: i32 = 281;
pub const ID_MEMORY_WIN: i32 = 282;
pub const ID_DATA_BP: i32 = 283;
pub const ID_DISASSEMBLY: i32 = 284;
pub const ID_MERGE: i32 = 285;
pub const ID_COVERAGE: i32 = 286;
pub const ID_HELP_STUDIO: i32 = 287;
pub const ID_HELP_RUST: i32 = 288;
pub const ID_HELP_ERRORS: i32 = 289;
pub const ID_ABOUT: i32 = 290;
/// Help > Check for Updates, and the newest release downloaded (from its thread).
pub const ID_CHECK_UPDATES: i32 = 2901;
pub const ID_UPDATE_READY: i32 = 2902;
/// A newer Phai Studio, found by the quiet look as it starts - offered on [`ID_UPDATE_FOUND`].
pub const ID_UPDATE_FOUND: i32 = 2907;
/// Theme > the project's style sheets, one item each; Theme > Edit the one in use.
pub const ID_THEME_FILE: i32 = 760;
pub const ID_THEME_EDIT: i32 = 790;
pub const ID_THEME_EDITOR: i32 = 791;
/// Tools > Theme > Theme Gallery: `ID_GALLERY + i` is `gallery::entries(..)[i]`.
pub const ID_GALLERY: i32 = 3300;
pub const ID_PACK_IMPORT: i32 = 3390;
pub const ID_PACK_SAVE: i32 = 3391;
/// Project > Add Form: a second window for the project.
pub const ID_ADD_FORM: i32 = 291;
/// Project > Add User Control: a control of the project's own, made as a form.
pub const ID_ADD_USER_CONTROL: i32 = 293;
pub const ID_IMPORT_WINFORMS: i32 = 2903;
pub const ID_IMPORT_ICONS: i32 = 2970;
/// Project > Icons: the project's icons drawn and changed (iconedit.rs).
pub const ID_ICONS: i32 = 3392;
pub const ID_VIEW_AI: i32 = 2904;
pub const ID_USER_SNIPPETS: i32 = 2905;
pub const ID_SUPPORT: i32 = 2906;
/// Project > Add Report: a printed report of the project's, designed in the Report Designer.
pub const ID_ADD_REPORT: i32 = 292;
/// Build > Build for Web: the project as a web page that installs as an app on phones.
pub const ID_BUILD_WEB: i32 = 294;
/// Build > Run in Browser: built for the web, served on this computer, opened.
pub const ID_RUN_WEB: i32 = 295;
/// Build > Run on Phone: built for the web, served to this network, its address as a QR code.
pub const ID_RUN_PHONE: i32 = 296;
/// Project > Web App (PWA): its name, short name, colours, orientation and icon on a phone.
pub const ID_WEB_APP: i32 = 297;
/// Build > Run as App: built for the web, served on this computer, opened in a window of its own
/// by Phai's web engine (phai-webapp and Phai Web Runtime), not the person's browser.
pub const ID_RUN_APP: i32 = 2971;
/// Build > Platform: one an entry of `crate::cargo::PLATFORMS` (2972 Windows, 2973 Linux, 2974 Linux ARM64).
pub const ID_PLATFORM: i32 = 2972;
/// Build > Build for All Platforms: Windows, then each Linux, one after another (every Phai app is
/// built for Windows and Linux); the platform chosen comes back after.
pub const ID_BUILD_PLATFORMS: i32 = ID_PLATFORM + crate::cargo::PLATFORMS.len() as i32;
/// View > Device Preview: the form on a phone's and a tablet's screen.
pub const ID_DEVICES: i32 = 298;
/// Build > Publish Web App: built for the web, then put on a folder, a server or GitHub Pages.
pub const ID_PUBLISH_WEB: i32 = 1689;
/// Edit > Search (Ctrl+Q): every command, Options page and file by name.
pub const ID_SEARCH: i32 = 299;
/// File > Pin Tab: the document kept at the left, its tab pinned.
pub const ID_PIN_TAB: i32 = 670;
/// File > Close All But Pinned.
pub const ID_CLOSE_UNPINNED: i32 = 671;
/// View > Window Layouts: Save Window Layout..., Reset Window Layout, and Apply (Ctrl+Alt+1 to 0).
pub const ID_SAVE_LAYOUT: i32 = 672;
pub const ID_RESET_LAYOUT: i32 = 673;
/// Format > Infer Anchors: each control's anchors guessed from where it is.
pub const ID_INFER_ANCHORS: i32 = 674;
/// View > Sample Data in Designer: made-up rows in the designer's lists and grids.
pub const ID_DESIGN_SAMPLES: i32 = 675;
/// Tools > Keyboard Shortcuts...: a key of one's own for any command.
pub const ID_KEYMAP: i32 = 676;
/// Edit > Go To > Go To Line (Ctrl+G).
pub const ID_GO_TO_LINE: i32 = 677;
/// Edit > Find and Replace > Replace in Files (Ctrl+Shift+H).
pub const ID_REPLACE_IN_FILES: i32 = 678;
/// Window > Next Document (Ctrl+Tab): the IDE Navigator.
pub const ID_SWITCHER: i32 = 679;
/// View > Full Screen (Shift+Alt+Enter).
pub const ID_FULL_SCREEN: i32 = 690;
/// View > Track Active Item: the file open chosen in the Project pane.
pub const ID_TRACK_ACTIVE: i32 = 691;
/// Debug > Run To Cursor (Ctrl+F10), Set Next Statement (Ctrl+Shift+F10), Insert Tracepoint,
/// Windows > Modules (Ctrl+Alt+U).
pub const ID_RUN_TO_CURSOR: i32 = 692;
pub const ID_SET_NEXT: i32 = 693;
pub const ID_TRACEPOINT: i32 = 694;
pub const ID_MODULES: i32 = 695;
/// Edit > Advanced: Expand Selection (Shift+Alt+=), Shrink Selection (Shift+Alt+-), Surround
/// With (Ctrl+K, Ctrl+S), Paste from Clipboard Ring (Ctrl+Shift+V).
pub const ID_EXPAND_SEL: i32 = 696;
pub const ID_SHRINK_SEL: i32 = 697;
pub const ID_SURROUND: i32 = 698;
pub const ID_CLIP_RING: i32 = 699;
/// View: White Space, Indent Guides, Column Guide.
pub const ID_WHITE_SPACE: i32 = 1990;
pub const ID_INDENT_GUIDES: i32 = 1991;
pub const ID_COLUMN_GUIDE: i32 = 1992;
/// View > Word Wrap (Ctrl+E, Ctrl+W).
pub const ID_WORD_WRAP: i32 = 1993;
/// View > Inline Hints: the types the code does not write, after their lines.
pub const ID_INLAY_HINTS: i32 = 1994;
/// View > Bracket Pair Colours, Sticky Scroll, Scroll Bar Map.
pub const ID_BRACKET_COLOURS: i32 = 1995;
pub const ID_STICKY_SCROLL: i32 = 1996;
pub const ID_SCROLL_MAP: i32 = 1997;
/// Tools > Compare Files..., View > Class View, Tools > Git's branches and stash.
pub const ID_COMPARE: i32 = 2101;
/// Tools > Disk Space of Builds...
pub const ID_DISK_SPACE: i32 = 2990;
/// Tools > Convert a PHP Site...: php_convert.phf, phs convert from a window.
pub const ID_PHP_CONVERT: i32 = 2908;
pub const ID_CLASS_VIEW: i32 = 2102;
pub const ID_BRANCHES: i32 = 2103;
pub const ID_NEW_BRANCH: i32 = 2104;
pub const ID_STASH: i32 = 2105;
pub const ID_STASH_POP: i32 = 2106;
/// The branch menu's branches: from this up.
pub const ID_SWITCH_BRANCH: i32 = 2200;
pub const ID_APPLY_LAYOUT: i32 = 680;
/// File > Recent: `ID_RECENT + n`, newest first.
pub const ID_RECENT: i32 = 160;
/// File > New from template: `ID_TEMPLATE + n` in `Template::ALL` order.
pub const ID_TEMPLATE: i32 = 170;
/// File > Open > Project..., Close Project; File > Recent Projects: `ID_RECENT_PROJECT + n`.
pub const ID_OPEN_PROJECT: i32 = 620;
pub const ID_CLOSE_PROJECT: i32 = 621;
pub const ID_RECENT_PROJECT: i32 = 622;
/// File > Open > Workspace...: a .phw, its projects together.
pub const ID_OPEN_WORKSPACE: i32 = 638;
/// Tools: Create GUID, and a command line in the project's folder.
pub const ID_CREATE_GUID: i32 = 631;
pub const ID_CMD_PROMPT: i32 = 632;
pub const ID_POWERSHELL: i32 = 633;
/// Tools > Options.
pub const ID_OPTIONS: i32 = 634;
/// Tools > Table Designer.
pub const ID_TABLE_DESIGNER: i32 = 635;
/// View > Terminal (Ctrl+`).
pub const ID_VIEW_TERMINAL: i32 = 637;
/// View > Other Windows: `ID_OTHER_WINDOW + n`, each tab of the bottom panel in its order.
pub const ID_OTHER_WINDOW: i32 = 640;
pub const ID_RELEASE: i32 = 144;
pub const ID_EDIT_MENUS: i32 = 113;
pub const ID_CUT: i32 = 115;
pub const ID_COPY: i32 = 116;
pub const ID_PASTE: i32 = 117;
pub const ID_DUPLICATE: i32 = 118;
pub const ID_SELECT_ALL: i32 = 119;
pub const ID_FRONT: i32 = 190;
pub const ID_BACK: i32 = 191;
pub const ID_LOCK: i32 = 192;
pub const ID_TAB_ORDER: i32 = 193;
pub const ID_GO_DEFINITION: i32 = 194;
pub const ID_RENAME: i32 = 195;
pub const ID_REFERENCES: i32 = 197;
pub const ID_COMMENT: i32 = 198;
/// One step of `--lsptest`, posted again and again until it is done.
pub const ID_LSP_TEST: i32 = 196;
/// Format menu and the Layout bar: `ID_FORMAT + Op as index` in `FORMATS` order.
pub const ID_FORMAT: i32 = 400;
pub const FORMATS: [phai_form::arrange::Op; 21] = {
    use phai_form::arrange::Op::*;
    [Lefts, Centers, Rights, Tops, Middles, Bottoms, SameWidth, SameHeight, SameSize, SpaceAcross, SpaceDown, AlignToGrid, SizeToGrid, MoreAcross, LessAcross, NoneAcross, MoreDown, LessDown, NoneDown, CenterAcross, CenterDown]
};
/// `ID_FORMAT` + the place of `op` in `FORMATS`.
pub fn format_id(op: phai_form::arrange::Op) -> i32 {
    ID_FORMAT + FORMATS.iter().position(|o| *o == op).unwrap_or(0) as i32
}
/// What the Format menu and the Layout bar call each of `FORMATS`.
pub fn format_names() -> [&'static str; 21] {
    [
        t("Align lefts"), t("Align centers"), t("Align rights"), t("Align tops"), t("Align middles"), t("Align bottoms"),
        t("Same width"), t("Same height"), t("Same size"), t("Space evenly across"), t("Space evenly down"),
        t("Align to grid"), t("Size to grid"), t("More space across"), t("Less space across"), t("No space across"),
        t("More space down"), t("Less space down"), t("No space down"), t("Center across"), t("Center down"),
    ]
}
pub const ID_EDIT_TOOLBAR: i32 = 114;
/// Toolbox buttons: the pointer, then each kind in `Kind::ALL` order.
pub const ID_TOOL: i32 = 300;
pub const ID_THEME_NEW: i32 = 130;
pub const ID_THEME_IMPORT: i32 = 131;
/// For the properties pane's Theme "…".
pub const ID_THEME_IMPORT_PUB: i32 = ID_THEME_IMPORT;
pub const ID_TOOL_PUB: i32 = ID_TOOL;
/// The toolbox's Menu bar and Toolbar: not controls - the form has one of each, edited in place.
pub const ID_TOOL_MENUBAR: i32 = 380;
pub const ID_TOOL_TOOLBAR: i32 = 381;
/// The Toolbox's Surface and 3D group (docs/toolbox-surface-3d.md), on forms for Phai OS: each
/// ready-made tool of `phai_form::surface::READY` in turn, then a Backstage page, a settings window
/// and the 3D viewer to come.
pub const ID_TOOL_READY: i32 = 382;
pub const ID_TOOL_SHEET: i32 = ID_TOOL_READY + phai_form::surface::READY.len() as i32;
pub const ID_TOOL_DIALOG: i32 = ID_TOOL_SHEET + 1;
pub const ID_TOOL_VIEWER3D: i32 = ID_TOOL_DIALOG + 1;
pub const ID_THEME_NONE: i32 = 132;
pub const ID_TOOLBAR: i32 = 200;
pub const ID_TOOLBOX: i32 = 201;
pub const ID_CANVAS: i32 = 202;
pub const ID_PROPS: i32 = 203;
pub const ID_STATUS: i32 = 204;
pub const ID_ERRORS: i32 = 205;
pub const ID_TABS: i32 = 206;
/// Tools > External Tools..., and each tool on the menu: `ID_EXT_TOOL + n`.
pub const ID_EXT_TOOLS: i32 = 2950;
/// Its own range, clear of every other command (2960 once ran into Build > Platform, Run as App and Import Icons).
pub const ID_EXT_TOOL: i32 = 3600;
/// `--lsp-try LINE:COL`: hover, then completion, asked there of the open file's server.
pub const ID_LSP_TRY: i32 = 2951;
/// The Standard bar, as Visual Studio's: back and forward, new and open, save and save all, undo
/// and redo, the Debug / Release box, Start with the project's name, Stop, Build, then Phai's own.
pub fn toolbar_items() -> Vec<(i32, &'static str, u16)> {
    vec![
        (ID_NAV_BACK, t("Navigate backward"), glyph::BACK),
        (ID_NAV_FORWARD, t("Navigate forward"), glyph::FORWARD),
        (0, "", 0),
        (ID_NEW_PROJECT, t("New project"), glyph::NEW_FOLDER),
        (ID_NEW, t("New form"), glyph::NEW),
        (ID_OPEN, t("Open"), glyph::OPEN),
        (ID_SAVE, t("Save"), glyph::SAVE),
        (ID_SAVE_ALL, t("Save all"), glyph::SAVE_ALL),
        (0, "", 0),
        (ID_UNDO, t("Undo"), glyph::UNDO),
        (ID_REDO, t("Redo"), glyph::REDO),
        (0, "", 0),
        (0, "gap:96", 0),
        (0, "", 0),
        (ID_RUN, t("Start"), glyph::PLAY),
        (ID_STOP, t("Stop"), glyph::STOP),
        (ID_BUILD, t("Build"), glyph::BUILD),
        (0, "", 0),
        (ID_PREVIEW, t("Preview"), glyph::MONITOR),
        (ID_THEME_TOGGLE, t("Theme"), glyph::BRIGHTNESS),
        (ID_LANG, t("Language"), glyph::LANGUAGE),
        (ID_CUSTOM_STD, t("Add or Remove Buttons"), glyph::DROPDOWN),
    ]
}
/// The Debug bar: Continue, Break All, Stop, then the three steps.
pub fn debug_items() -> Vec<(i32, &'static str, u16)> {
    vec![
        (ID_RUN, t("Continue"), glyph::PLAY),
        (ID_BREAK_ALL, t("Break All"), glyph::PAUSE),
        (ID_STOP, t("Stop Debugging"), glyph::STOP),
        (0, "", 0),
        (ID_STEP_INTO, t("Step Into"), glyph::STEP_INTO),
        (ID_STEP_OVER, t("Step Over"), glyph::STEP_OVER),
        (ID_STEP_OUT, t("Step Out"), glyph::STEP_OUT),
    ]
}
/// The Layout bar of the form designer, as Visual Studio's.
pub fn layout_items() -> Vec<(i32, &'static str, u16)> {
    use phai_form::arrange::Op::*;
    let n = format_names();
    let f = |op: phai_form::arrange::Op, g: u16| (format_id(op), n[FORMATS.iter().position(|o| *o == op).unwrap_or(0)], g);
    vec![
        f(AlignToGrid, glyph::LAY_GRID),
        (0, "", 0),
        f(Lefts, glyph::LAY_LEFTS),
        f(Centers, glyph::LAY_CENTERS),
        f(Rights, glyph::LAY_RIGHTS),
        (0, "", 0),
        f(Tops, glyph::LAY_TOPS),
        f(Middles, glyph::LAY_MIDDLES),
        f(Bottoms, glyph::LAY_BOTTOMS),
        (0, "", 0),
        f(SameWidth, glyph::LAY_SAME_WIDTH),
        f(SizeToGrid, glyph::LAY_SIZE_GRID),
        f(SameHeight, glyph::LAY_SAME_HEIGHT),
        f(SameSize, glyph::LAY_SAME_SIZE),
        (0, "", 0),
        f(SpaceAcross, glyph::LAY_SPACE_ACROSS),
        f(MoreAcross, glyph::LAY_MORE_ACROSS),
        f(LessAcross, glyph::LAY_LESS_ACROSS),
        f(NoneAcross, glyph::LAY_NONE_ACROSS),
        (0, "", 0),
        f(SpaceDown, glyph::LAY_SPACE_DOWN),
        f(MoreDown, glyph::LAY_MORE_DOWN),
        f(LessDown, glyph::LAY_LESS_DOWN),
        f(NoneDown, glyph::LAY_NONE_DOWN),
        (0, "", 0),
        f(CenterAcross, glyph::LAY_CENTER_ACROSS),
        f(CenterDown, glyph::LAY_CENTER_DOWN),
        (0, "", 0),
        (ID_FRONT, t("Bring to front"), glyph::LAY_FRONT),
        (ID_BACK, t("Send to back"), glyph::LAY_BACK),
        (0, "", 0),
        (ID_TAB_ORDER, t("Tab order"), glyph::LAY_TAB_ORDER),
        (ID_CUSTOM_LAYOUT, t("Add or Remove Buttons"), glyph::DROPDOWN),
    ]
}
pub const ID_OPEN_LATER: i32 = 2900;

/// A row of a menu: a command (its id, words and key), a line between (id 0, no words), or a menu within (its
/// rows in `items`). `checked`: ticked as the menu opens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cmd {
    pub id: i32,
    pub label: String,
    pub key: String,
    pub checked: bool,
    pub items: Vec<Cmd>,
}

impl Cmd {
    fn line() -> Cmd {
        Cmd::default()
    }
    pub fn is_line(&self) -> bool {
        self.id == 0 && self.label.is_empty() && self.items.is_empty()
    }
}

/// What the menus show that changes as Studio is used: the project's name, the files and projects opened lately,
/// Debug or Release, the platform built for, the panes shown, the language, the controls locked.
#[derive(Clone, Debug, Default)]
pub struct MenuState {
    pub project: Option<String>,
    pub recent_files: Vec<PathBuf>,
    pub recent_projects: Vec<PathBuf>,
    pub release: bool,
    pub platform: usize,
    /// Toolbox, Explorer, Properties, Output.
    pub panes: [bool; 4],
    pub thai: bool,
    pub dark: bool,
    pub locked: bool,
}

/// The menu bar: each menu's title and rows, as Windows' IDE has them (ide.rs `build_menu`: the same ids, words and
/// keys, a key given in Tools > Keyboard Shortcuts in place of the menu's own). What one system has not yet (the
/// debugger's windows on Linux) is still listed; the window greys what it cannot run ([`runs_on_linux`]).
pub fn menu_tree(s: &MenuState) -> Vec<(String, Vec<Cmd>)> {
    let add = |m: &mut Vec<Cmd>, id: i32, label: &str, key: &str| {
        let own = crate::keymap::key_of(id);
        m.push(Cmd { id, label: label.to_string(), key: own.unwrap_or_else(|| key.to_string()), ..Cmd::default() });
    };
    let tick = |m: &mut Vec<Cmd>, id: i32, on: bool| {
        if let Some(c) = m.iter_mut().rev().find(|c| c.id == id) {
            c.checked = on;
        }
    };
    let sep = |m: &mut Vec<Cmd>| m.push(Cmd::line());
    let sub = |label: &str, items: Vec<Cmd>| Cmd { label: label.to_string(), items, ..Cmd::default() };
    let project = s.project.clone().unwrap_or_else(|| t("project").to_string());
    let mut bar = Vec::new();

    // File
    let mut new = Vec::new();
    add(&mut new, ID_NEW_PROJECT, t("Project..."), "Ctrl+Shift+N");
    add(&mut new, ID_NEW, t("Form"), "Ctrl+N");
    sep(&mut new);
    for (k, tpl) in phai_design::templates::Template::ALL.iter().enumerate() {
        add(&mut new, ID_TEMPLATE + k as i32, t(tpl.name()), "");
    }
    let mut open = Vec::new();
    add(&mut open, ID_OPEN_PROJECT, t("Project..."), "Ctrl+Shift+O");
    add(&mut open, ID_OPEN_WORKSPACE, t("Workspace..."), "");
    add(&mut open, ID_OPEN, t("File..."), "Ctrl+O");
    let mut file = vec![sub(t("New"), new), sub(t("Open"), open)];
    add(&mut file, ID_START_WINDOW, t("Start Window"), "");
    sep(&mut file);
    add(&mut file, ID_CLOSE, t("Close"), "Ctrl+F4");
    add(&mut file, ID_PIN_TAB, t("Pin Tab"), "");
    add(&mut file, ID_CLOSE_UNPINNED, t("Close All But Pinned"), "");
    add(&mut file, ID_CLOSE_PROJECT, t("Close Project"), "");
    sep(&mut file);
    add(&mut file, ID_SAVE, t("Save"), "Ctrl+S");
    add(&mut file, ID_SAVE_AS, t("Save as..."), "");
    add(&mut file, ID_SAVE_ALL, t("Save all"), "Ctrl+Shift+S");
    sep(&mut file);
    let mut rm = Vec::new();
    for (k, p) in s.recent_files.iter().enumerate() {
        add(&mut rm, ID_RECENT + k as i32, &format!("&{} {}", k + 1, p.display()), "");
    }
    file.push(sub(t("Recent Files"), rm));
    let mut rp = Vec::new();
    for (k, p) in s.recent_projects.iter().enumerate() {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        add(&mut rp, ID_RECENT_PROJECT + k as i32, &format!("&{} {}", k + 1, name.replace('&', "&&")), "");
    }
    file.push(sub(t("Recent Projects"), rp));
    sep(&mut file);
    add(&mut file, ID_EXIT, t("Exit"), "Alt+F4");
    bar.push((t("&File").to_string(), file));

    // Edit
    let mut edit = Vec::new();
    add(&mut edit, ID_UNDO, t("Undo"), "Ctrl+Z");
    add(&mut edit, ID_REDO, t("Redo"), "Ctrl+Y");
    sep(&mut edit);
    add(&mut edit, ID_CUT, t("Cut"), "Ctrl+X");
    add(&mut edit, ID_COPY, t("Copy"), "Ctrl+C");
    add(&mut edit, ID_PASTE, t("Paste"), "Ctrl+V");
    add(&mut edit, ID_DUPLICATE, t("Duplicate"), "Ctrl+D");
    add(&mut edit, ID_DELETE, t("Delete"), "Del");
    sep(&mut edit);
    add(&mut edit, ID_SELECT_ALL, t("Select all"), "Ctrl+A");
    sep(&mut edit);
    add(&mut edit, ID_GO_DEFINITION, t("Go To Definition"), "F12");
    add(&mut edit, ID_PEEK, t("Peek Definition"), "Alt+F12");
    add(&mut edit, ID_PARAM_INFO, t("Parameter Info"), "Ctrl+Shift+Space");
    add(&mut edit, ID_QUICK_ACTIONS, t("Quick Actions and Refactorings..."), "Ctrl+.");
    add(&mut edit, ID_REFERENCES, t("Find All References"), "Shift+F12");
    add(&mut edit, ID_CALLS, t("View Call Hierarchy"), "Ctrl+K, Ctrl+T");
    add(&mut edit, ID_RENAME, t("Rename..."), "Ctrl+R, Ctrl+R");
    add(&mut edit, ID_COMMENT, t("Toggle Comment"), "Ctrl+/");
    add(&mut edit, ID_FORMAT_DOC, t("Format Document"), "Ctrl+K, Ctrl+D");
    add(&mut edit, ID_FOLD, t("Toggle Outlining Expansion"), "Ctrl+M, Ctrl+M");
    add(&mut edit, ID_FOLD_ALL, t("Toggle All Outlining"), "Ctrl+M, Ctrl+L");
    add(&mut edit, ID_FIND_IN_FILES, t("Find in Files..."), "Ctrl+Shift+F");
    add(&mut edit, ID_REPLACE_IN_FILES, t("Replace in Files..."), "Ctrl+Shift+H");
    let mut adv = Vec::new();
    add(&mut adv, ID_EXPAND_SEL, t("Expand Selection"), "Shift+Alt+=");
    add(&mut adv, ID_SHRINK_SEL, t("Shrink Selection"), "Shift+Alt+-");
    add(&mut adv, ID_SURROUND, t("Surround With..."), "Ctrl+K, Ctrl+S");
    add(&mut adv, ID_CLIP_RING, t("Paste from Clipboard Ring..."), "Ctrl+Shift+V");
    sep(&mut adv);
    add(&mut adv, ID_COMMENT_ON, t("Comment Selection"), "Ctrl+K, Ctrl+C");
    add(&mut adv, ID_COMMENT_OFF, t("Uncomment Selection"), "Ctrl+K, Ctrl+U");
    add(&mut adv, ID_UPPER, t("Make Uppercase"), "Ctrl+Shift+U");
    add(&mut adv, ID_LOWER, t("Make Lowercase"), "Ctrl+U");
    edit.push(sub(t("Advanced"), adv));
    add(&mut edit, ID_GO_TO_ALL, t("Go to All..."), "Ctrl+T");
    add(&mut edit, ID_GO_TO_LINE, t("Go to Line..."), "Ctrl+G");
    add(&mut edit, ID_SWITCHER, t("Next Document"), "Ctrl+Tab");
    add(&mut edit, ID_SEARCH, t("Search..."), "Ctrl+Q");
    add(&mut edit, ID_SNIPPET, t("Insert Snippet..."), "Ctrl+K, Ctrl+X");
    add(&mut edit, ID_BM_TOGGLE, t("Toggle Bookmark"), "Ctrl+K, Ctrl+K");
    add(&mut edit, ID_BM_NEXT, t("Next Bookmark"), "Ctrl+K, Ctrl+N");
    add(&mut edit, ID_BM_PREV, t("Previous Bookmark"), "Ctrl+K, Ctrl+P");
    add(&mut edit, ID_BM_CLEAR, t("Clear Bookmarks"), "Ctrl+K, Ctrl+L");
    add(&mut edit, ID_MOVE_UP, t("Move Line Up"), "Alt+Up");
    add(&mut edit, ID_MOVE_DOWN, t("Move Line Down"), "Alt+Down");
    sep(&mut edit);
    add(&mut edit, ID_NEXT_ERROR, t("Go To Next Error"), "F8");
    add(&mut edit, ID_PREV_ERROR, t("Go To Previous Error"), "Shift+F8");
    bar.push((t("&Edit").to_string(), edit));

    // View
    let mut view = Vec::new();
    add(&mut view, ID_VIEW_CODE, t("Code"), "F7");
    add(&mut view, ID_VIEW_DESIGNER, t("Designer"), "Shift+F7");
    add(&mut view, ID_NAV_BACK, t("Navigate backward"), "Ctrl+-");
    add(&mut view, ID_NAV_FORWARD, t("Navigate forward"), "Ctrl+Shift+-");
    sep(&mut view);
    add(&mut view, ID_PREVIEW, t("Preview"), "Ctrl+Shift+F4");
    add(&mut view, ID_DEVICES, t("Device Preview"), "");
    add(&mut view, ID_CLASS_VIEW, t("Class View"), "Ctrl+Shift+C");
    add(&mut view, ID_DESIGN_SAMPLES, t("Sample Data in Designer"), "");
    add(&mut view, ID_FULL_SCREEN, t("Full Screen"), "Shift+Alt+Enter");
    add(&mut view, ID_WORD_WRAP, t("Word Wrap"), "Ctrl+E, Ctrl+W");
    add(&mut view, ID_INLAY_HINTS, t("Inline Hints"), "");
    add(&mut view, ID_BRACKET_COLOURS, t("Bracket Pair Colours"), "");
    add(&mut view, ID_STICKY_SCROLL, t("Sticky Scroll"), "");
    add(&mut view, ID_SCROLL_MAP, t("Scroll Bar Map"), "");
    add(&mut view, ID_WHITE_SPACE, t("White Space"), "");
    add(&mut view, ID_INDENT_GUIDES, t("Indent Guides"), "");
    add(&mut view, ID_COLUMN_GUIDE, t("Column Guide at 100"), "");
    add(&mut view, ID_TRACK_ACTIVE, t("Track Active Item in Project"), "");
    let mut layouts = Vec::new();
    add(&mut layouts, ID_SAVE_LAYOUT, t("Save Window Layout..."), "");
    add(&mut layouts, ID_RESET_LAYOUT, t("Reset Window Layout"), "");
    view.push(sub(t("Window Layouts"), layouts));
    sep(&mut view);
    add(&mut view, ID_VIEW_TOOLBOX, t("Toolbox"), "Ctrl+Alt+X");
    add(&mut view, ID_VIEW_EXPLORER, t("Project explorer"), "Ctrl+Alt+L");
    add(&mut view, ID_VIEW_PROPS, t("Properties"), "F4");
    add(&mut view, ID_VIEW_OUTPUT, t("Errors and output"), "Ctrl+Alt+O");
    for (id, on) in [ID_VIEW_TOOLBOX, ID_VIEW_EXPLORER, ID_VIEW_PROPS, ID_VIEW_OUTPUT].into_iter().zip(s.panes) {
        tick(&mut view, id, on);
    }
    add(&mut view, ID_VIEW_SERVERS, t("Server Explorer"), "Ctrl+Alt+S");
    add(&mut view, ID_VIEW_OUTLINE, t("Document Outline"), "Ctrl+Alt+T");
    add(&mut view, ID_VIEW_AI, t("AI Assistant"), "Ctrl+\\, Ctrl+C");
    add(&mut view, ID_VIEW_TERMINAL, t("Terminal"), "Ctrl+`");
    add(&mut view, ID_SPLIT, t("Split"), "");
    add(&mut view, ID_NEW_WINDOW, t("New Window"), "");
    add(&mut view, ID_TASK_LIST, t("Task List"), "Ctrl+\\, Ctrl+T");
    sep(&mut view);
    add(&mut view, ID_THAI, "ไทย", "");
    add(&mut view, ID_ENGLISH, "English", "");
    tick(&mut view, ID_THAI, s.thai);
    tick(&mut view, ID_ENGLISH, !s.thai);
    sep(&mut view);
    add(&mut view, ID_FORM_OWN_WORDS, t("Form in Its Own Words"), "");
    add(&mut view, ID_FORM_NEXT_LANGUAGE, t("Form in the Next Language"), "");
    bar.push((t("&View").to_string(), view));

    // Format: each kind of arranging in a menu of its own, by its place in FORMATS
    let groups: [(&str, &[(i32, &str)]); 6] = [
        (t("Align"), &[(ID_FORMAT, t("Lefts")), (ID_FORMAT + 1, t("Centers")), (ID_FORMAT + 2, t("Rights")), (0, ""), (ID_FORMAT + 3, t("Tops")), (ID_FORMAT + 4, t("Middles")), (ID_FORMAT + 5, t("Bottoms")), (0, ""), (ID_FORMAT + 11, t("to Grid"))]),
        (t("Make Same Size"), &[(ID_FORMAT + 6, t("Width")), (ID_FORMAT + 7, t("Height")), (ID_FORMAT + 8, t("Both")), (0, ""), (ID_FORMAT + 12, t("Size to Grid"))]),
        (t("Horizontal Spacing"), &[(ID_FORMAT + 9, t("Make Equal")), (ID_FORMAT + 13, t("Increase")), (ID_FORMAT + 14, t("Decrease")), (ID_FORMAT + 15, t("Remove"))]),
        (t("Vertical Spacing"), &[(ID_FORMAT + 10, t("Make Equal")), (ID_FORMAT + 16, t("Increase")), (ID_FORMAT + 17, t("Decrease")), (ID_FORMAT + 18, t("Remove"))]),
        (t("Center in Form"), &[(ID_FORMAT + 19, t("Horizontally")), (ID_FORMAT + 20, t("Vertically"))]),
        (t("Order"), &[(ID_FRONT, t("Bring to Front")), (ID_BACK, t("Send to Back"))]),
    ];
    let mut fmt = Vec::new();
    for (k, (label, items)) in groups.iter().enumerate() {
        if k == 2 || k == 4 || k == 5 {
            sep(&mut fmt);
        }
        let mut m = Vec::new();
        for (id, name) in items.iter() {
            if *id == 0 {
                sep(&mut m);
            } else {
                add(&mut m, *id, name, "");
            }
        }
        fmt.push(sub(label, m));
    }
    sep(&mut fmt);
    add(&mut fmt, ID_INFER_ANCHORS, t("Infer Anchors"), "");
    add(&mut fmt, ID_LOCK, t("Lock Controls"), "");
    tick(&mut fmt, ID_LOCK, s.locked);
    add(&mut fmt, ID_TAB_ORDER, t("Tab Order"), "");
    bar.push((t("F&ormat").to_string(), fmt));

    // Build: the whole workspace (its Solution), then the one project
    let mut build = Vec::new();
    add(&mut build, ID_BUILD_ALL, t("Build Solution"), "Ctrl+Shift+B");
    add(&mut build, ID_REBUILD_ALL, t("Rebuild Solution"), "");
    add(&mut build, ID_CLEAN_ALL, t("Clean Solution"), "");
    add(&mut build, ID_BATCH_BUILD, t("Batch Build..."), "");
    add(&mut build, ID_ANALYSE_ALL, t("Run Code Analysis on Solution"), "Alt+F11");
    add(&mut build, ID_CANCEL_BUILD, t("Cancel Build"), "Ctrl+Break");
    sep(&mut build);
    add(&mut build, ID_BUILD, &tf("Build {0}", &[&project]), "Ctrl+B");
    add(&mut build, ID_REBUILD, &tf("Rebuild {0}", &[&project]), "");
    add(&mut build, ID_CLEAN, &tf("Clean {0}", &[&project]), "");
    add(&mut build, ID_ANALYSE, &tf("Run Code Analysis on {0}", &[&project]), "");
    sep(&mut build);
    add(&mut build, ID_PUBLISH, &tf("Publish {0}...", &[&project]), "");
    add(&mut build, ID_BUILD_WEB, t("Build for Web (PWA)"), "");
    add(&mut build, ID_RUN_WEB, t("Run in Browser"), "");
    add(&mut build, ID_RUN_APP, t("Run as App"), "");
    add(&mut build, ID_RUN_PHONE, t("Run on Phone..."), "");
    add(&mut build, ID_PUBLISH_WEB, t("Publish Web App..."), "");
    sep(&mut build);
    add(&mut build, ID_DEBUG, "Debug", "");
    add(&mut build, ID_RELEASE, "Release", "");
    tick(&mut build, ID_DEBUG, !s.release);
    tick(&mut build, ID_RELEASE, s.release);
    sep(&mut build);
    for (i, p) in crate::cargo::PLATFORMS.iter().enumerate() {
        add(&mut build, ID_PLATFORM + i as i32, p.1, "");
        tick(&mut build, ID_PLATFORM + i as i32, s.platform == i);
    }
    add(&mut build, ID_BUILD_PLATFORMS, t("Build for All Platforms"), "");
    bar.push((t("&Build").to_string(), build));

    // Debug
    let mut debug = Vec::new();
    add(&mut debug, ID_RUN, t("Start Debugging"), "F5");
    add(&mut debug, ID_RUN_NODEBUG, t("Start Without Debugging"), "Ctrl+F5");
    add(&mut debug, ID_BREAK_ALL, t("Break All"), "Ctrl+Alt+Break");
    add(&mut debug, ID_STOP, t("Stop Debugging"), "Shift+F5");
    add(&mut debug, ID_RESTART, t("Restart"), "Ctrl+Shift+F5");
    add(&mut debug, ID_ATTACH, t("Attach to Process..."), "Ctrl+Alt+P");
    add(&mut debug, ID_DETACH, t("Detach All"), "");
    sep(&mut debug);
    add(&mut debug, ID_STEP_INTO, t("Step Into"), "F11");
    add(&mut debug, ID_STEP_OVER, t("Step Over"), "F10");
    add(&mut debug, ID_STEP_OUT, t("Step Out"), "Shift+F11");
    add(&mut debug, ID_RUN_TO_CURSOR, t("Run To Cursor"), "Ctrl+F10");
    add(&mut debug, ID_SET_NEXT, t("Set Next Statement"), "Ctrl+Shift+F10");
    sep(&mut debug);
    add(&mut debug, ID_ADD_WATCH, t("Add Watch..."), "Shift+F9");
    add(&mut debug, ID_IMMEDIATE, t("Immediate Window"), "Ctrl+Alt+I");
    add(&mut debug, ID_DIAG_TOOLS, t("Show Diagnostic Tools"), "Ctrl+Alt+F2");
    add(&mut debug, ID_BREAKPOINTS_WIN, t("Breakpoints Window"), "Ctrl+Alt+B");
    add(&mut debug, ID_THREADS_WIN, t("Threads Window"), "Ctrl+Alt+H");
    add(&mut debug, ID_EXCEPTIONS, t("Exception Settings..."), "Ctrl+Alt+E");
    add(&mut debug, ID_MEMORY_WIN, t("Memory Window"), "Ctrl+Alt+M");
    add(&mut debug, ID_DISASSEMBLY, t("Disassembly"), "Ctrl+Alt+D");
    add(&mut debug, ID_DATA_BP, t("New Data Breakpoint..."), "");
    add(&mut debug, ID_MODULES, t("Modules"), "Ctrl+Alt+U");
    sep(&mut debug);
    add(&mut debug, ID_TOGGLE_BP, t("Toggle Breakpoint"), "F9");
    add(&mut debug, ID_BP_CONDITION, t("Breakpoint Condition..."), "Alt+F9");
    add(&mut debug, ID_TRACEPOINT, t("Insert Tracepoint..."), "");
    add(&mut debug, ID_CLEAR_BPS, t("Delete All Breakpoints"), "Ctrl+Shift+F9");
    bar.push((t("&Debug").to_string(), debug));

    // Project
    let mut proj = Vec::new();
    add(&mut proj, ID_ADD_FORM, t("Add Form..."), "Ctrl+Shift+A");
    add(&mut proj, ID_ADD_USER_CONTROL, t("Add User Control..."), "");
    add(&mut proj, ID_ADD_REPORT, t("Add Report..."), "");
    add(&mut proj, ID_IMPORT_WINFORMS, t("Import WinForms Form..."), "");
    add(&mut proj, ID_ICONS, t("Icons..."), "");
    add(&mut proj, ID_IMPORT_ICONS, t("Import Icons (SVG)..."), "");
    sep(&mut proj);
    add(&mut proj, ID_MANAGE_CRATES, t("Manage Crates..."), "");
    sep(&mut proj);
    add(&mut proj, ID_PROJECT_PROPS, &tf("{0} Properties...", &[&project]), "Alt+F7");
    add(&mut proj, ID_WEB_APP, t("Web App (PWA)..."), "");
    bar.push((t("&Project").to_string(), proj));

    // Tools: Data, Test, Git and the form's Theme within it
    let mut test = Vec::new();
    add(&mut test, ID_RUN_TESTS, &tf("Run Tests of {0}", &[&project]), "Ctrl+R, T");
    add(&mut test, ID_RUN_ALL_TESTS, t("Run All Tests"), "Ctrl+R, A");
    sep(&mut test);
    add(&mut test, ID_COVERAGE, t("Analyze Code Coverage for All Tests"), "");
    let mut gitm = Vec::new();
    add(&mut gitm, ID_GIT_CHANGES, t("Git Changes..."), "Ctrl+0, Ctrl+G");
    add(&mut gitm, ID_BRANCHES, t("Switch Branch..."), "");
    add(&mut gitm, ID_NEW_BRANCH, t("New Branch..."), "");
    add(&mut gitm, ID_STASH, t("Stash Changes"), "");
    add(&mut gitm, ID_STASH_POP, t("Pop Stash"), "");
    sep(&mut gitm);
    add(&mut gitm, ID_GIT_HISTORY, t("View History of This File..."), "");
    add(&mut gitm, ID_MERGE, t("Resolve Merge Conflicts..."), "");
    add(&mut gitm, ID_GIT_BLAME, t("Show Line Blame"), "");
    let mut data = Vec::new();
    add(&mut data, ID_ADD_CONNECTION, t("Connect to Database..."), "");
    sep(&mut data);
    add(&mut data, ID_NEW_QUERY, t("New Query"), "");
    add(&mut data, ID_EXECUTE, t("Execute Query"), "Ctrl+Shift+E");
    add(&mut data, ID_FORMAT_QUERY, t("Format Query"), "");
    sep(&mut data);
    add(&mut data, ID_TABLE_DESIGNER, t("Database Designer..."), "");
    let mut th = Vec::new();
    add(&mut th, ID_THEME_EDITOR, t("Theme Editor..."), "");
    sep(&mut th);
    add(&mut th, ID_THEME_NEW, t("New theme from the standard..."), "");
    add(&mut th, ID_THEME_IMPORT, t("Import CSS..."), "");
    sep(&mut th);
    add(&mut th, ID_PACK_IMPORT, t("Import Theme Pack..."), "");
    add(&mut th, ID_PACK_SAVE, t("Save Theme to Your Library..."), "");
    sep(&mut th);
    add(&mut th, ID_THEME_NONE, t("No theme"), "");
    let mut tools = vec![sub(t("D&ata"), data), sub(t("&Test"), test), sub(t("&Git"), gitm), sub(t("&Theme"), th)];
    sep(&mut tools);
    add(&mut tools, ID_CUSTOM_STD, t("Customize Toolbar..."), "");
    sep(&mut tools);
    add(&mut tools, ID_CREATE_GUID, t("Create GUID"), "");
    sep(&mut tools);
    let mut look = Vec::new();
    add(&mut look, ID_LIGHT, t("Light"), "");
    add(&mut look, ID_DARK, t("Dark"), "");
    tick(&mut look, ID_LIGHT, !s.dark);
    tick(&mut look, ID_DARK, s.dark);
    tools.push(sub(t("Studio Colours"), look));
    let mut cmd = Vec::new();
    add(&mut cmd, ID_CMD_PROMPT, t("Command Prompt"), "");
    add(&mut cmd, ID_POWERSHELL, "PowerShell", "");
    tools.push(sub(t("Command Line"), cmd));
    sep(&mut tools);
    add(&mut tools, ID_EXT_TOOLS, t("External Tools..."), "");
    sep(&mut tools);
    add(&mut tools, ID_COMPARE, t("Compare Files..."), "");
    add(&mut tools, ID_DISK_SPACE, t("Disk Space of Builds..."), "");
    add(&mut tools, ID_PHP_CONVERT, t("Convert a PHP Site..."), "");
    add(&mut tools, ID_USER_SNIPPETS, t("Code Snippets..."), "");
    add(&mut tools, ID_KEYMAP, t("Keyboard Shortcuts..."), "");
    add(&mut tools, ID_OPTIONS, t("Options..."), "");
    bar.push((t("T&ools").to_string(), tools));

    // Help
    let mut help = Vec::new();
    add(&mut help, ID_HELP_STUDIO, t("Phai Studio Guide"), "F1");
    add(&mut help, ID_HELP_RUST, t("Learn Rust"), "");
    add(&mut help, ID_HELP_ERRORS, t("Reading Compiler Errors"), "");
    sep(&mut help);
    add(&mut help, ID_CHECK_UPDATES, t("Check for Updates..."), "");
    add(&mut help, ID_SUPPORT, t("Support Phai Studio..."), "");
    add(&mut help, ID_ABOUT, t("About Phai Studio"), "");
    bar.push((t("&Help").to_string(), help));
    bar
}

/// Every command of the menus, with the way to it (`File > Save`), its words and keys: what Search and Tools >
/// Keyboard Shortcuts list.
pub fn all_commands(bar: &[(String, Vec<Cmd>)]) -> Vec<(i32, String, String)> {
    fn walk(items: &[Cmd], path: &str, out: &mut Vec<(i32, String, String)>) {
        for c in items {
            let label = crate::commands::plain(&c.label);
            if !c.items.is_empty() {
                walk(&c.items, &format!("{path} > {label}"), out);
            } else if c.id != 0 {
                out.push((c.id, format!("{path} > {label}"), c.key.clone()));
            }
        }
    }
    let mut out = Vec::new();
    for (title, items) in bar {
        walk(items, &plain(title), &mut out);
    }
    out
}

/// Words with Windows' `&` (the underlined letter) taken out; `&&` stays one `&`.
pub fn plain(label: &str) -> String {
    label.replace("&&", "\u{1}").replace('&', "").replace('\u{1}', "&")
}

/// Whether command `id` runs in Linux's main window yet: the rest are greyed there, and listed in HANDOFF until each
/// comes (the debugger, the designers of menus, reports, icons and themes, Server Explorer, the web's builds...).
pub fn runs_on_linux(id: i32) -> bool {
    let recent = (ID_RECENT..ID_RECENT + 9).contains(&id) || (ID_RECENT_PROJECT..ID_RECENT_PROJECT + 9).contains(&id);
    let platform = (ID_PLATFORM..ID_PLATFORM + crate::cargo::PLATFORMS.len() as i32).contains(&id);
    let format = (ID_FORMAT..ID_FORMAT + FORMATS.len() as i32).contains(&id);
    recent
        || platform
        || format
        || matches!(
            id,
            ID_NEW | ID_NEW_PROJECT | ID_OPEN | ID_OPEN_PROJECT | ID_START_WINDOW | ID_CLOSE | ID_CLOSE_PROJECT | ID_SAVE | ID_SAVE_AS | ID_SAVE_ALL | ID_EXIT
                | ID_UNDO | ID_REDO | ID_CUT | ID_COPY | ID_PASTE | ID_DELETE | ID_SELECT_ALL | ID_COMMENT | ID_UPPER | ID_LOWER | ID_GO_TO_LINE | ID_SEARCH | ID_SWITCHER
                | ID_VIEW_CODE | ID_VIEW_DESIGNER | ID_VIEW_TOOLBOX | ID_VIEW_EXPLORER | ID_VIEW_PROPS | ID_VIEW_OUTPUT | ID_THAI | ID_ENGLISH
                | ID_FRONT | ID_BACK | ID_LOCK
                | ID_BUILD_ALL | ID_REBUILD_ALL | ID_CLEAN_ALL | ID_ANALYSE_ALL | ID_CANCEL_BUILD | ID_BUILD | ID_REBUILD | ID_CLEAN | ID_ANALYSE | ID_DEBUG | ID_RELEASE | ID_BUILD_PLATFORMS
                | ID_RUN | ID_RUN_NODEBUG | ID_STOP | ID_RESTART | ID_RUN_TESTS | ID_RUN_ALL_TESTS
                | ID_MANAGE_CRATES | ID_GIT_CHANGES | ID_KEYMAP | ID_OPTIONS | ID_ABOUT | ID_HELP_STUDIO | ID_HELP_RUST | ID_HELP_ERRORS
                | ID_CUSTOM_STD | ID_CUSTOM_LAYOUT
                | ID_ERROR_LIST | ID_SHOW_OUTPUT | ID_NEXT_ERROR | ID_PREV_ERROR | ID_FIND_IN_FILES
        )
}
