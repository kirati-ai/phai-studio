# What the system gives a program, and what phai-ui takes

**One list for every Phai program** (the owner, 2026-12-10: "น่าจะรวมกันได้ ชื่อ phai-ui"): moved here from
`phai-os/crates/phai-app/docs/events.md` with a column for Studio's Win32 forms (phai-ui's own controls) beside
the forms drawn by phai-surface (phai-app, becoming `phai_ui::app`: docs/phai-ui-merge.md). A Win32 form gets much
from the system's own controls (IME, the text box menu, screen readers); a drawn form must take each itself.

The owner, 2026-12-10: "มันต้องได้ ทุกอย่าง ทุก ฟังก์ชั่นใน windows", "ทำให้ได้ event ให้ครบๆ ทั้งหมด ทั้ง linux และ windows"
(phai-studio docs/requests.md). Studio's programs draw everything themselves (phai-surface), so nothing the
system's own controls give for free comes to them unless phai-app takes it. This is the whole list, in order of
what people meet first. Each row: **ทำแล้ว** (done, with the name a program sees), **ยัง** (to do, next first), or
**ไม่ทำ** (not done, why). A message not in this list is answered by the system's default (`DefWindowProcW`).
Keep it current: a new event gets its row in the same change.

Linux means Phai Desktop's Wayland (phai-display) through `wl.rs` and `run_unix` in lib.rs; other compositors
speak the same protocols.

## The pointer

| What | ฟอร์ม Win32 (phai-ui) | ฟอร์มวาดเอง บน Windows | ฟอร์มวาดเอง บน Linux (Wayland) | A program sees |
|---|---|---|---|---|
| Move, leave | ทำแล้ว WM_MOUSEMOVE, WM_MOUSELEAVE (`MOUSE_MOVE`, `MOUSE_ENTER`, `MOUSE_LEAVE`) | ทำแล้ว WM_MOUSEMOVE, WM_MOUSELEAVE | ทำแล้ว wl_pointer motion, enter, leave | `moved`, `Pointer` |
| Left, right, middle button | ทำแล้ว WM_*BUTTON* (`MOUSE_DOWN`, `MOUSE_UP`, `CLICK`), WM_CONTEXTMENU | ทำแล้ว WM_*BUTTON* | ทำแล้ว wl_pointer button | `press`, `Program::context` |
| Side buttons (back, forward) | ทำแล้ว WM_APPCOMMAND from any control (the form's event `app_command`, `AppCommandEventArgs`; the web: mouseup 3/4) | ทำแล้ว WM_APPCOMMAND (and WM_XBUTTON* through it) | ทำแล้ว 2026-12-13 wl_pointer button BTN_SIDE/EXTRA/BACK/FORWARD (`AppCommand::from_evdev`) | `Program::app_command`; a Win32 form's `app_command` (`sys::AppCommand`, one enum for both) |
| Wheel down and across | ทำแล้ว WM_MOUSEWHEEL, WM_MOUSEHWHEEL (`MOUSE_WHEEL`) | ทำแล้ว WM_MOUSEWHEEL, WM_MOUSEHWHEEL | ทำแล้ว wl_pointer axis; ยัง axis_value120 (high-resolution wheels), axis_source/frame (a touchpad's own scroll) | `Pointer::Wheel` |
| Double and triple click | ทำแล้ว WM_LBUTTONDBLCLK, GetDoubleClickTime (`DOUBLE_CLICK`) | ทำแล้ว counted by phai-app with Windows' double-click time (`sys::double_click_time`, GetDoubleClickTime) | ทำแล้ว counted | `press` |
| Pointer shape | ทำแล้ว WM_SETCURSOR (Cursor) | ทำแล้ว WM_SETCURSOR | ยัง wp_cursor_shape_v1 | the form's kinds |
| The frameless window's edges and buttons, Snap layouts | ทำแล้ว WM_NCHITTEST, WM_NCCALCSIZE (หน้าต่างมีกรอบของระบบ; Snap ของระบบ) | ทำแล้ว WM_NCHITTEST (HTMAXBUTTON), WM_NC* | ยัง xdg_toplevel move/resize from the program's own bar | `frameless`, `drag` |

## Touch, pen, touchpad

| What | ฟอร์ม Win32 (phai-ui) | ฟอร์มวาดเอง บน Windows | ฟอร์มวาดเอง บน Linux (Wayland) | A program sees |
|---|---|---|---|---|
| Fingers: tap, pan and fling, long press, pinch | ระบบให้กับ control ของมันเอง (เลื่อน แตะ); ทำแล้ว chart: WM_GESTURE หนีบซูมรอบนิ้ว ลากเลื่อนเมื่อซูมอยู่ (ไม่ซูม: Windows เลื่อนฟอร์ม); panel/picture ที่ฟัง MouseDown/MouseMove: นิ้วลากเป็นเมาส์ (SetGestureConfig ปิด pan) | ทำแล้ว WM_POINTER* (touch.rs) | ยัง wl_touch down/motion/up/cancel into the same touch.rs | clicks, wheel, Ctrl+wheel |
| Pen | ทำแล้ว as the mouse (Windows makes it so) | ทำแล้ว as the mouse (Windows makes it so) | ยัง zwp_tablet_v2 | the mouse |
| Pen pressure, tilt, eraser | ทำแล้ว a control's MouseDown/Move/Up carry `pen` (`sys::Pen`: pressure, tilt, eraser, side button; WM_POINTER pen info matched to the mouse messages Windows makes of it) | ทำแล้ว `Program::pen(x, y, Pen)` before the mouse of the same pen; the eraser read from Windows' bytes, not yet tried with a real pen's eraser | ยัง zwp_tablet_tool_v2 | (a drawing program) |
| Touchpad pinch and swipe | ทำแล้ว Windows sends Ctrl+wheel | ทำแล้ว Windows sends Ctrl+wheel for a pinch | ยัง zwp_pointer_gestures_v1 pinch/swipe | Ctrl+wheel |

## The keyboard

| What | ฟอร์ม Win32 (phai-ui) | ฟอร์มวาดเอง บน Windows | ฟอร์มวาดเอง บน Linux (Wayland) | A program sees |
|---|---|---|---|---|
| Keys, letters, Thai | ทำแล้ว control ของระบบ, WM_KEYDOWN/UP, WM_CHAR (`KEY_DOWN`, `KEY_UP`, `KEY_PRESS`) | ทำแล้ว WM_KEYDOWN/UP, WM_CHAR (with surrogate pairs) | ทำแล้ว wl_keyboard key, keymap, modifiers | `Key`, `typed` |
| Alt alone, Alt+key, F10 | ทำแล้ว WM_SYSKEY*, เมนูของระบบ | ทำแล้ว WM_SYSKEY*, WM_SYSCHAR | ทำแล้ว | `Alt`, menu bar |
| Where a key is (any layout) | ทำแล้ว (KeyEventArgs scan code) | ทำแล้ว | ทำแล้ว | `key_place` |
| Key repeat as the system is set | ทำแล้ว Windows repeats | ทำแล้ว Windows repeats | ทำแล้ว 2026-12-13 wl_keyboard repeat_info: a held key said again at the compositor's rate (`sys::KeyRepeat`; before, it was not repeated at all) | `Key` |
| IME (Chinese, Japanese, Korean; Thai needs none) | ทำแล้ว control EDIT ของระบบ | ทำแล้ว the words being composed drawn in the box with the keyboard, underlined, the caret in them (`Live::composing`, `edit::composed`; a password shows dots), given words typed as letters; a click elsewhere types them first; the keyboard moved by the program drops them; the IME's choices under the box; no box of ours with the keyboard: Windows' own window. Tried with Microsoft IME (Japanese): `japanese_is_composed_in_the_box` | ยัง zwp_text_input_v3 | `typed` |
| Focus lost | ทำแล้ว WM_KILLFOCUS (`LEAVE`) | ทำแล้ว WM_KILLFOCUS (keys held let go) | ทำแล้ว 2026-12-13 wl_keyboard leave (keys held let go, the repeat stopped) | — |
| Focus come back | ทำแล้ว WM_SETFOCUS (`ENTER`) | ทำแล้ว WM_SETFOCUS: drawn again | ทำแล้ว 2026-12-13 wl_keyboard enter: drawn again | — |

## The window

| What | ฟอร์ม Win32 (phai-ui) | ฟอร์มวาดเอง บน Windows | ฟอร์มวาดเอง บน Linux (Wayland) | A program sees |
|---|---|---|---|---|
| Size, maximised, full screen | ทำแล้ว WM_SIZE, WM_GETMINMAXINFO (`RESIZE`, WindowState) | ทำแล้ว WM_SIZE, `maximized`, `Order::Fullscreen` | ทำแล้ว xdg_toplevel configure | size |
| Close | ทำแล้ว WM_CLOSE (FormClosing) | ทำแล้ว WM_CLOSE | ทำแล้ว xdg_toplevel close | `closing` |
| Screen scale (DPI) | ทำแล้ว WM_DPICHANGED: ขนาดที่ Windows ให้ ตัวอักษรทุก control ตามสเกลใหม่ (ฟอนต์คู่ไปกลับ ไม่สร้างเพิ่มเมื่อลากไปมา) ที่ของ control ตาม layout | ทำแล้ว WM_DPICHANGED | ทำแล้ว wl_output scale, wp_fractional_scale_v1 | drawn sharp |
| Dark or light, text size | ทำแล้ว WM_SETTINGCHANGE, WM_SYSCOLORCHANGE (ธีมตาม Windows) | ทำแล้ว WM_SETTINGCHANGE | ยัง xdg-desktop-portal Settings (color-scheme) | `system_dark` |
| Minimized, shown again (stop drawing while unseen) | ทำแล้ว ระบบไม่วาด control ที่ไม่เห็น | ทำแล้ว minimized (IsIconic): nothing drawn, the program's tick goes on; drawn whole when shown again | ยัง xdg_toplevel suspended state | (less work) |
| A screen added or removed, resolution | ทำแล้ว WM_DISPLAYCHANGE: หน้าต่างที่ไม่อยู่บนจอใดกลับมาบนจอ | ทำแล้ว WM_DISPLAYCHANGE: a window left on no screen comes back onto one | ยัง wl_output global_remove | — |
| Bring to front by another program (single instance) | ทำแล้ว `sys::single_instance` in `main` and `sys::listen_for_others(hwnd)`: brought forward, the arguments in `sys::others()` on `sys::WM_ANOTHER`; the form event `another_instance` (`AnotherInstanceEventArgs`: run() asks for one copy) | ทำแล้ว `sys::single_instance(app_id, args)` before `run` (a named mutex, WM_COPYDATA to the first's listening window, AllowSetForegroundWindow): the first restored and brought forward, `Program::another_instance(args)`; the first not answering in 2 s: both run | ยัง xdg_activation_v1 | — |
| Keep the screen awake (video, slides) | ทำแล้ว `phai_ui::sys::keep_awake` | ทำแล้ว `phai_ui::sys::keep_awake` | ยัง zwp_idle_inhibit_manager_v1 | `phai_ui::sys::keep_awake` |

## The system and the shell

| What | ฟอร์ม Win32 (phai-ui) | ฟอร์มวาดเอง บน Windows | ฟอร์มวาดเอง บน Linux (Wayland) | A program sees |
|---|---|---|---|---|
| Clipboard words | ทำแล้ว WM_CUT/COPY/PASTE/CLEAR ของ control | ทำแล้ว | ยัง wl_data_device selection | Ctrl+C/X/V, the text box menu |
| Clipboard pictures and files | ทำแล้ว CF_DIB (กราฟ); CF_HDROP: `app::clipboard_files`, `set_clipboard_files` (C#'s FileDropList) | ทำแล้ว CF_HDROP with cut or copy (`sys::clipboard_files`, `sys::set_clipboard_files`; Explorer's Preferred DropEffect); CF_DIB `sys::clipboard_picture`, `set_clipboard_picture` (24/32 bits, bitfields, top-down; Win32 forms `app::clipboard_image`, C#'s GetImage) | ยัง | — |
| Clipboard changed | ทำแล้ว WM_CLIPBOARDUPDATE (the form event `clipboard_changed`, `sys::listen_to_clipboard`) | ทำแล้ว AddClipboardFormatListener for every window, WM_CLIPBOARDUPDATE to `Program::clipboard_changed` | ยัง wl_data_device selection | ("Paste" on or off at once) |
| Middle-click paste (primary selection) | ไม่ทำ: not Windows' way | ไม่ทำ: not Windows' way | ยัง zwp_primary_selection_v1 | — |
| Files dropped in | ทำแล้ว WM_DROPFILES (`DRAG_DROP`) | ทำแล้ว WM_DROPFILES | ยัง wl_data_device drop | `files_dropped` |
| Dragging things out (a link, a picture, a file) | ทำแล้ว ระหว่าง control ในโปรแกรม (drag.rs); ออกนอกโปรแกรม `drag::drag_out` (the shell's data object, SHDoDragDrop; words and files; `do_drag_drop` hands over when the pointer leaves); a picture `DragOut::Picture` (CF_DIB) | ทำแล้ว `drag::drag_out` (the same, the window as `HWND`), pictures too | ยัง wl_data_source | — |
| Dropped words and links (not files) | ทำแล้ว IDropTarget (`drag::take_drops`): a control that hears DragDrop (or AllowDrop) gets words and a link's address as `text`, files as before (copied, never moved) | ทำแล้ว the same: `Program::takes_words`, `words_dropped(x, y, words)`; files still `files_dropped` | ยัง | — |
| The text box's right-click menu | ทำแล้ว เมนูของ EDIT ของระบบ | ทำแล้ว | ทำแล้ว (phai-app draws it) | `text_menu` |
| Media keys | ทำแล้ว WM_APPCOMMAND 11-14, 46-47 (`app_command`; the web: Media* keys) | ทำแล้ว WM_APPCOMMAND 11-14, 46-47 | ทำแล้ว 2026-12-13 KEY_PLAYPAUSE, KEY_NEXTSONG, KEY_BACK... (`AppCommand::from_evdev`) | `app_command` |
| Pick files, save as | ทำแล้ว (OpenFileDialog, SaveFileDialog; `FILE_OK`) | ทำแล้ว IFileDialog | ยัง xdg-desktop-portal FileChooser | `Order::PickFiles` |
| Print | ทำแล้ว (PrintDocument; `PRINT_PAGE`) | ทำแล้ว | ยัง | `Order::Print` |
| Progress on the taskbar button | ทำแล้ว `phai_ui::taskbar::set_progress` (ตัวเดียวกับฟอร์มวาดเอง) | ทำแล้ว ITaskbarList3 | ยัง (Phai Desktop's dock: com.canonical Unity LauncherEntry is not ours; a phai-display event) | `set_progress` |
| Notifications | ทำแล้ว NotifyIcon (ถาด, Shell_NotifyIcon) | ทำแล้ว Shell_NotifyIcon | ยัง xdg-desktop-portal Notification | `notify`, `notification_clicked` |
| Jump list | ทำแล้ว `phai_ui::taskbar::set_jump_list` | ทำแล้ว ICustomDestinationList | ยัง (.desktop Actions, written by the installer) | `taskbar::set_jump_list` |
| Signed out, shut down, sleep, wake | ทำแล้ว WM_POWERBROADCAST (device.rs), WM_QUERYENDSESSION/WM_ENDSESSION: FormClosing ก่อน Windows จบ (`ClosingEventArgs::windows_ending`) | ทำแล้ว WM_QUERYENDSESSION/WM_ENDSESSION: `closing` in a turn of its own before Windows ends it (Phai Browser: its tabs saved, 102 ms); ทำแล้ว WM_POWERBROADCAST PBT_APMRESUMEAUTOMATIC to `Program::woke` (check the clock, the network) | ยัง logind PrepareForSleep through phai-display | `closing` |
| Screen readers (Narrator, Orca) | ทำแล้ว control ของระบบ (MSAA ของ Windows); ยัง control ที่วาดเอง (grid, chart) | ยัง UI Automation (WM_GETOBJECT): needs the accesskit crates, a download the owner decides | ยัง AT-SPI | — |
| High contrast | ทำแล้ว SPI_GETHIGHCONTRAST (theme.rs) | ทำแล้ว SPI_GETHIGHCONTRAST, read again on WM_SETTINGCHANGE: `Theme::high_contrast` from Windows' colours (GetSysColor), the program's theme and CSS set aside and given back (`drawn::follow_contrast`); not tried with contrast on (it would change the owner's screen) | ยัง portal contrast | — |
| Reduce motion | ทำแล้ว chart's grow-in follows SPI_GETCLIENTAREAANIMATION (`sys::motion_on`) | ทำแล้ว SPI_GETCLIENTAREAANIMATION, read again on WM_SETTINGCHANGE: the springs jump (`Springs::jump`), nothing swings | ยัง portal | (springs off) |

## Order of the rows still to do (Windows first, then the same on Linux)

0. Win32 forms (phai-ui): the four left are done (2026-12-13): side and media buttons (the form event `app_command`),
   clipboard changed (`clipboard_changed`; both tested on a real window: apps/sample/tests/side_button.rs), fingers on charts
   (pinch, pan) and on panels the program draws on, drag out (`drag::drag_out`: what it carries tested; the drag itself not yet
   tried with a mouse into another program). Done 2026-12-10: scale change, session end, screen removed, taskbar progress and
   jump list (`phai_ui::taskbar`), keep awake (`phai_ui::sys`).
1. Windows: done 2026-12-13: clipboard changed, sleep and wake, minimized, IME words drawn inline.
2. Windows: done 2026-12-13: drag out, words dropped in (OLE), clipboard pictures and files, high contrast, reduce motion, pen,
   one copy at a time (`another_instance`). Windows' side of ม6 is whole.
3. **Next (the owner, 2026-12-13: "ทำ ม6 ฝั่ง Linux ต่อเลย").** Linux: done 2026-12-13 (phai-os's session): side and media buttons,
   repeat_info, keyboard enter/leave (unit tests; built for musl; not yet tried on Phai Desktop in QEMU). Left: wl_touch into touch.rs,
   axis_value120 and touchpad frames, clipboard and drops (wl_data_device), cursor shape, portal: settings, files, notifications.
4. Screen readers on both (after the owner's word on accesskit).
