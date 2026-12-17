# `.phf`: รูปแบบไฟล์ฟอร์ม และโค้ดที่สร้าง

> นามสกุลไฟล์ฟอร์มคือ **`.phf`** (Phai Form) ตั้งแต่ 0.2.6 — เดิมชื่อ `.phaiform` ซึ่ง Studio ยังเปิดได้ และเมื่อเปิดโปรเจกต์เก่า
> จะถามว่าจะเปลี่ยนชื่อฟอร์มทั้งโปรเจกต์เป็น `.phf` ไหม (ใช้ `git mv` ถ้าไฟล์อยู่ใน git ประวัติไม่หาย แล้วเขียน `_ui.rs` ใหม่ให้)

ขั้น 0 ของ `PLAN.md` · 2026-11-16 · รุ่นรูปแบบ `format = 1`

## หลัก

- **TOML** อ่านง่าย diff ใน git ได้ แก้มือได้ถ้าจำเป็น
- **ข้อความเป็นคีย์อังกฤษ** ผ่าน `t()` ของ `phai-ui` คำแปลไทยอยู่ในตารางของโปรเจกต์ ไม่อยู่ในฟอร์ม
- **ตำแหน่ง/ขนาดเป็น design pixel ที่ 96 DPI** ตอนรันคูณตาม DPI ของจอ (`phai_ui::layout`)
- **หน้าตามาจาก CSS** ฟอร์มบอกแค่ `class`/`id` ของ control สีและเส้นอยู่ในไฟล์ `.css`
- **ไฟล์ที่ designer สร้างห้ามแก้มือ** โค้ดของผู้ใช้อยู่อีกไฟล์ designer ไม่อ่านโค้ดผู้ใช้กลับเข้ามา

## ไฟล์ในโปรเจกต์

```
my_app/
  Cargo.toml
  build.rs                 manifest Common Controls 6 (สร้างให้ครั้งเดียว)
  theme.css                ธีมของโปรแกรม (ไม่ใส่ = ธีมสว่างในตัว)
  src/
    main.rs                ผู้ใช้ (สร้างให้ครั้งเดียว)
    text.rs                ตารางคำแปลไทย ผู้ใช้เติมเอง + เทสต์จับคำที่ยังไม่แปล
    main_window.phf   designer เขียน
    main_window_ui.rs      designer เขียนทุกครั้งที่บันทึก — ห้ามแก้
    main_window.rs         ผู้ใช้: event handler (สร้างโครงให้ครั้งแรก)
```

สร้าง `_ui.rs` โดยไม่เปิดหน้าต่าง (เขียน `.phf` เอง, build script, CI):

```
phai-studio --gen src              ทุกฟอร์มใต้โฟลเดอร์ (ไม่นับ target และโฟลเดอร์ที่ขึ้นต้นด้วย .)
phai-studio --gen --check src      ไม่เขียนอะไร บอกว่า _ui.rs ไหนไม่ตรงกับฟอร์ม และจบด้วย 1
```

เขียนแบบเดียวกับกดบันทึกใน designer: `_ui.rs` ทุกครั้ง, `<ชื่อ>.rs` ถ้ายังไม่มี, และบรรทัด `mod` ใน main.rs
ของฟอร์มที่ยังไม่ได้ประกาศ ตัวไฟล์ `.phf` ไม่ถูกเขียนใหม่ ส่วน `--check` ไม่นับความต่างของท้ายบรรทัด (CRLF จาก git)

## ตัวอย่าง

```toml
format = 1

[form]
name = "MainWindow"            # ชื่อ struct; ไฟล์เป็น main_window_ui.rs / main_window.rs
title = "Customers"            # คีย์อังกฤษ → t("Customers")
size = [480, 320]              # พื้นที่ client ตอนออกแบบ
min_size = [360, 240]
theme = "theme.css"            # ไม่ใส่ = ธีมในตัว; ตอนพัฒนา phai-ui เฝ้าไฟล์ แก้แล้วเห็นทันที
font_size = 10                 # pt ของทุก control; ไม่ใส่ = ฟอนต์ระบบ 9 pt (control ตั้ง font_size ของตัวเองทับได้)

[[menu]]
label = "&File"
items = [
  { id = "open", label = "Open...", key = "Ctrl+O" },   # กดได้จริงทั้งหน้าต่าง ก่อนกล่องที่มีเคอร์เซอร์ (phai_ui::keys); สองจังหวะได้: "Ctrl+K, Ctrl+C"
  # มาตรฐานเดียวทุกโปรแกรม (เจ้าของ 2026-12-15): คีย์ลัดทุกตัวเขียนเป็นแถวเมนูในฟอร์ม ไม่เขียนในโค้ดของโปรแกรม
  # คีย์ที่เขียนได้: Ctrl+อักษร, Ctrl+Shift+อักษร, F1-F12, Shift+F1-F12, Ctrl+F1-F12, Ctrl+Alt+..., Alt+Shift+...,
  # Ctrl+Enter, Shift+Enter, Ctrl+Shift+Enter (Enter เปล่าไม่ใช่คีย์ลัด); คีย์ที่ไม่มีที่ในเมนูที่เห็น ให้เป็นแถวของเมนูบน
  # menubar ที่ไม่ได้แสดง (เช่น "key_ชื่อคำสั่ง" ในเมนู view ของเอกสารไผ่); Shift+F10 กับปุ่มเมนูเป็นของ Studio:
  # Program::context_at_caret (โปรแกรมที่มีเคอร์เซอร์ของตัวเอง) แล้วจึง context ที่กล่องที่มีแป้นพิมพ์
  { separator = true },
  { id = "exit", label = "Exit" },
]

[[toolbar]]
id = "save"
label = "Save"                 # เป็น tooltip — toolbar มีแต่ไอคอน
glyph = "SAVE"                 # ชื่อใน phai_ui::icon::glyph

[[control]]
kind = "label"
id = "name_label"
text = "Name"
bounds = [11, 11, 60, 23]      # x, y, กว้าง, สูง

[[control]]
kind = "edit"
id = "name"
bounds = [83, 11, 386, 23]
anchor = "left top right"      # ค่าเริ่มต้น "left top"

[[control]]
kind = "list"
id = "customers"
columns = [["Name", 200], ["Phone", 120]]
bounds = [11, 41, 458, 230]
anchor = "all"

[[control]]
kind = "button"
id = "ok"
text = "OK"
class = "primary"              # CSS: button.primary
bounds = [313, 286, 75, 23]
anchor = "right bottom"
on_click = "ok_clicked"        # ชื่อเมธอดในไฟล์ของผู้ใช้

[[control]]
kind = "statusbar"
id = "status"
dock = "bottom"
parts = [120]
```

## ช่องของ control

| ช่อง | ใช้กับ | ความหมาย |
|---|---|---|
| `kind` | ทุกตัว | `label` `edit` `textarea` `button` `checkbox` `radio` `combo` `list` `date` `number` `slider` `progress` `group` `tabs` `statusbar` `tree` `picture` `browser` `chart` `timer` `flow` `table` `richtext` `grid` `contextmenu` |
| `id` | ทุกตัว | ชื่อ field ใน struct ที่สร้าง และ `#id` ใน CSS — snake_case ห้ามซ้ำ ไม่ใช่คำสงวนของ Rust และไม่ใช่ชื่อที่หน้าต่างใช้เอง (`hwnd` `font` `layout` `area`) |
| `text` | label, edit, textarea, button, checkbox, radio, group | คีย์อังกฤษ (edit = ข้อความเริ่มต้น ไม่แปล) |
| `bounds` | ทุกตัวที่ไม่ dock | `[x, y, w, h]` design px |
| `anchor` | | `left` `top` `right` `bottom` รวมกันได้, `all`, `none` |
| `dock` | | `top` `bottom` `left` `right` `fill` — ตามลำดับในไฟล์ |
| `class` | | CSS class คั่นด้วยเว้นวรรค |
| `language` | textarea | `text` (ช่องข้อความธรรมดา) หรือภาษาโค้ด `sql` `rust` `css` `toml` — เป็นช่องเขียนโค้ดของ phai-editor: สีตามภาษา เลขบรรทัด ช่วยเติมคำ (`phai_editor::view::set_words`, `set_members` ให้คำของมันเอง ไม่ต้องมี language server) ในโค้ดยังเป็น `TextBox` เหมือนเดิม; Studio ใส่ `phai-editor` ใน Cargo.toml ให้เอง |
| `enabled`, `visible` | | ค่าเริ่มต้น `true` |
| `checked` | checkbox, radio | |
| `group` | radio | เลขกลุ่ม radio ที่เลือกได้ทีละตัว |
| `password` | edit | |
| `items` | combo | คีย์อังกฤษ |
| `columns` | list, grid | `[หัว, กว้าง]` |
| `column_props` | grid | ค่าของแต่ละคอลัมน์ตามลำดับ (ดูหัวข้อ Data grid) |
| `tabs` + `page` | tabs / ตัวอื่น | `tabs = ["General", "Advanced"]`; control ที่มี `page = 1` ขึ้นเฉพาะแท็บที่ 2 |
| `tab_strip` | tabs | `false` = ตอนรันไม่แสดงแถบแท็บ (ไม่วาด ไม่รับคลิก ไม่รับ Tab) แต่หน้ายังสลับได้ด้วย `ui.<id>.select_tab(i)` — แบบหน้าต่าง Options ที่เลือกหน้าจาก tree ข้าง ๆ; ใน designer ยังเห็นแท็บไว้เลือกหน้าที่จะออกแบบ |
| `parts` | statusbar | ความกว้างของช่องด้านขวา |
| `items` | combo, tree | รายการ; ของ tree เว้นหน้าบรรทัด 2 ช่องต่อหนึ่งชั้น เช่น `["Thailand", "  Bangkok"]` |
| `context_menu` | ทุกตัว | id ของ contextmenu ที่ขึ้นเมื่อคลิกขวา; contextmenu มี `items` เป็น `"เมธอด \| ข้อความ"` (`-` คือเส้นคั่น, เมนูย่อย ติ๊ก ซ่อน: หัวข้อ "โปรแกรมในถาด") |
| `cols` | table | จำนวนคอลัมน์ (ค่าเริ่ม 2); control ที่อยู่ในกรอบ flow/table ถูกจัดวางให้เอง |
| `image` | picture | ไฟล์รูป PNG/JPEG/BMP/GIF จากโฟลเดอร์โปรเจกต์ (ตอนรัน: ข้างโปรแกรม หรือที่ที่รัน) หรือพาธเต็ม |
| `url` | browser | หน้าเว็บที่เปิดเมื่อหน้าต่างเปิด (https://...) ว่างไว้ = หน้าว่าง; เปลี่ยนตอนรันด้วย `ui.<id>.navigate(url)` (หรือ `file:///...` ไฟล์ในเครื่อง); `on_change` ทำงานเมื่อหน้าเว็บส่งข้อความด้วย `window.chrome.webview.postMessage("...")` อ่านด้วย `ui.<id>.message()` (เทสต์จำลองด้วย `phai_ui::browser::receive`) |
| `value` | timer | ช่วงเวลาเป็นมิลลิวินาที (ค่าเริ่ม 1000); timer ไม่ต้องมี `bounds` - อยู่ใน component tray ใต้ฟอร์ม |
| `min` `max` `value` | number, slider, progress | ช่วงค่าและค่าเริ่มต้น (ค่าเริ่ม 0, 100, 0) |
| `font_size` | | pt ของ control นี้ ทับของฟอร์ม |
| `bold` | | ตัวหนา — `font-weight: bold` |
| `back_color` `fore_color` `border_color` | | สีแบบ CSS (`#12855f`, `rgb(…)`, `orange`) ทับธีม — `background` `color` `border-color`; หรือตัวแปรของธีม `var(--pane-back)` / `var(--pane-back, #fbeeee)` ที่อ่านจากธีมตอนนั้น จึงตามเมื่อสลับสว่าง/มืด (สีของ grid `header_back_color` `alternate_row_color` ก็ใช้ `var()` ได้) |
| `radius` | | มุมมน px 0–50 — `border-radius` |
| `on_click` `on_change` `on_select` `on_tick` | | ชื่อเมธอด handler (date, number, slider, textarea ใช้ `on_change`; list, tree ใช้ `on_select`; timer ใช้ `on_tick`) |

designer ตรวจทุกช่องตอนเปิดไฟล์ ช่องที่ไม่รู้จักหรือค่าที่ผิดเป็น error บอกบรรทัด ไม่ข้ามเงียบๆ แบบเดียวกับ CSS

## property แบบ WinForms (ตาราง `crates/phai-form/src/props.rs`)

property อื่นของฟอร์มและ control เขียนเป็น `ชื่อ = ค่า` ธรรมดา ไม่ใส่บรรทัดที่เป็นค่าเริ่มต้น ตารางเดียวบอก
ชื่อ, ชนิดค่า, ค่าเริ่มต้น, ชนิด control ที่มี, หมวดใน Properties และคำอธิบาย — Properties, ตัวตรวจไฟล์,
codegen และ canvas อ่านจากตารางนี้ทั้งหมด control เรียก `phai_ui::props::<ชื่อ>(control, ค่า)` หลังสร้าง

```toml
[form]
border = "fixed_dialog"      # FormBorderStyle: sizable fixed_single fixed_dialog fixed_tool sizable_tool none
accept_button = "ok"         # Enter กดปุ่มนี้; cancel_button = Esc
maximize_box = false         # minimize_box, control_box, top_most, show_in_taskbar
start_hidden = true          # StartHidden: สร้างแล้วไม่แสดง (โปรแกรมในถาด) - หัวข้อ "โปรแกรมในถาด"
opacity = 95                 # %
icon = "app.ico"             # ไฟล์ในโปรเจกต์ ฝังในโปรแกรมด้วย include_bytes!
min_size = [300, 200]        # max_size
back_color = "#fffbeb"       # fore_color — CSS window { } ของทั้งโปรแกรม

[[control]]
kind = "edit"
id = "name"
read_only = true             # max_length, placeholder, text_align, char_casing, tooltip, cursor, tab_index, tab_stop

[[control]]
kind = "button"
id = "ok"
dialog_result = "ok"         # คลิกแล้วปิดหน้าต่าง; show_dialog() คืน DialogResult::Ok
```

รายการเต็มต่อชนิด control: `docs/winforms-parity.md`

รายการแบบไอคอน (ListView + ImageList) เช่นหน้ารายการเครื่องของ PhaiDesk:

```toml
[[control]]
kind = "list"
id = "computers"
dock = "fill"                                   # fill ได้ที่ที่ขอบอื่นเหลือ ไม่ว่าจะอยู่ก่อนหรือหลัง statusbar
view = "large_icons"
icons = "MONITOR #12855f, MONITOR #9aa59f"      # รูปของแถว: ชื่อ glyph + สี (LargeImageList, SmallImageList)
icon_spacing = [120, 76]                        # ที่ว่างต่อรายการ ให้ชื่อยาวใต้ไอคอนแสดงครบ
```

ในโค้ด: `ui.computers.items_add_with_icon(&["ACC-PC01

control ที่โปรแกรมวาดเอง (event `Paint` ของ WinForms) — panel หรือ picture: `events = { paint = "draw_screen" }`
→ `fn draw_screen(&mut self, ui, e: &phai_ui::paint::PaintEventArgs)`: `e.clear("#2a2a2c")`, `e.fill_rect`, `e.draw_line`,
`e.draw_text`, `e.draw_text_centered`, `e.draw_pixels(&bgra, (w, h), e.fit(w, h))` (ภาพ BGRA เช่นจากการจับหน้าจอ),
`e.hdc()` สำหรับ GDI เอง — วาดลงภาพในหน่วยความจำก่อนแล้วขึ้นจอทีเดียว ไม่กะพริบ; `ui.screen.invalidate()` ให้วาดใหม่,
`ui.screen.client_size()` ขนาดพื้นที่วาด; `e.draw_rect` (ขอบสี่เหลี่ยม), `e.text_size("คำ")` / `e.text_size_bold` (กว้าง สูง
แบบ `TextRenderer.MeasureText`), `e.draw_text_bold`, `e.draw_glyph(phai_ui::icon::glyph::KEY, x, y, 14, "#e08a00")`;
วาดลงภาพในหน่วยความจำโดยไม่มีหน้าต่าง: `phai_ui::paint::picture(Some(ui.screen.hwnd()), w, h, "#fff", |e| ...)` ได้พิกเซล RGBA
(บันทึกเป็น PNG ด้วย `phai_ui::shot::save_png`); ลากใน MouseDown แล้วเมาส์ออกนอก control ก็ยังได้ MouseMove/MouseUp:
`ui.screen.set_capture(true)` ใน MouseDown, `set_capture(false)` ใน MouseUp (Capture ของ WinForms)

ลากของออกนอกโปรแกรม (2026-12-13, docs/events.md): `phai_ui::drag::drag_out(ui.files.hwnd(), DragOut::Files(&paths))` หรือ
`DragOut::Text("...")` ใน MouseDown/MouseMove ขณะกดปุ่มค้าง ไปวางใน Explorer เมล ตัวแก้ข้อความ ฯลฯ ได้ (ภาพของที่ลากของ Windows, Esc ยกเลิก)
คืน true เมื่อมีโปรแกรมรับ ไฟล์ให้คัดลอกหรือทำทางลัดเท่านั้น ไม่ให้ย้าย (วางแล้วไฟล์ของโปรแกรมไม่หาย) `drag::do_drag_drop`
(ลากคำระหว่าง control) ส่งต่อให้เองเมื่อเมาส์ออกนอกหน้าต่างของโปรแกรม ฟอร์มวาดเองบน Windows ใช้ตัวเดียวกัน (`HWND(h as _)`)

คอลัมน์ของ list ชิดซ้าย/กลาง/ขวา: `column_align = "left, right, left"` (ColumnHeader.TextAlign — ขนาดไฟล์ชิดขวา)
กล่องถาม/แจ้งแบบ `MessageBox.Show`: `phai_ui::form::message_box(ui.hwnd, "ลบไหม?", "Files", MessageBoxButtons::YesNo, MessageBoxIcon::Question) == DialogResult::Yes`
ตำแหน่ง (`bounds`) นับจากบนสุดของพื้นที่ในหน้าต่าง รวม toolbar ด้วย (แบบ WinForms) — control ที่ไม่ dock วางใต้ toolbar (y ≥ 34)

ไอคอนหน้าคำของปุ่ม (Button.Image): `glyph = "NEW"` ชื่อ glyph ของ `phai_ui::glyph` (NEW DELETE UP DOWN REFRESH ...) - Windows วาด glyph ของฟอนต์ไอคอน
Linux วาดไอคอนสีของ Studio ที่ความหมายเดียวกัน (`phai_ui::os::menu::icon_of` แบบเดียวกับ toolbar) ชื่อที่ไม่มีหรือว่าง: คำอย่างเดียว; เว็บยังแสดงแต่คำ
แบบตัวอักษร: `font_family = "Consolas"` (= CSS `#id { font-family: Consolas }`; ใน theme.css ใช้กับชนิดหรือ class ได้)
ช่องพิมพ์เปลี่ยนเป็นจุดรหัสผ่านตอนรัน: `ui.answer.set_password(true)` (UseSystemPasswordChar)

หน้าต่างถามแล้วอ่านค่ากลับหลังปิด (แบบอ่าน field ของฟอร์ม WinForms หลัง `ShowDialog()`):
`if let (DialogResult::Ok, Some(f)) = AskFormUi::show_dialog_for(ui.hwnd, AskForm::new(..)) { f.answer }` —
อ่านค่าจาก control เก็บไว้ใน event `closed` ของฟอร์ม (`[form] events = { closed = "closed" }`)

ปุ่มข้างของเมาส์ (ย้อนกลับ ไปหน้า) และปุ่มเบราว์เซอร์/สื่อบนคีย์บอร์ด จาก control ไหนในหน้าต่างก็ได้ (2026-12-13, docs/events.md):
`[form] events = { app_command = "side_button" }` แล้ว `fn side_button(&mut self, ui: &MainWindowUi, e: &AppCommandEventArgs)`
`match e.command { AppCommand::Back => { ...; e.set_handled(); } _ => {} }` ที่ไม่ `set_handled` Windows ทำต่อเอง (ปุ่มสื่อไปถึงโปรแกรมเล่นเพลง)
ชื่อเดียวกับ `Program::app_command` ของฟอร์มวาดเอง (`phai_ui::sys::AppCommand`); บนเว็บได้จาก mouseup ปุ่ม 3/4 และปุ่ม `Browser*`/`Media*`
ตัวอย่าง: apps/sample `main_window.rs`, เทสต์ `cargo test -p phai-sample --test side_button -- --ignored`
มีการคัดลอก (ในโปรแกรมนี้หรือโปรแกรมอื่น) ให้ปุ่มวางใช้ได้ทันที: `[form] events = { clipboard_changed = "copied" }` (Windows: WM_CLIPBOARDUPDATE,
ฟอร์มฟังตั้งแต่สร้างจนปิด; บนเว็บไม่มี) ฟอร์มวาดเอง: `Program::clipboard_changed`; ฟังเองได้ด้วย `phai_ui::sys::listen_to_clipboard(hwnd, true)`
somchai"], 1)`, `set_item_icon(row, n)`, `set_icons("...")`

## หน้าตาตามสถานะ และ transition (แท็บ Style 🖌)

```toml
[[control]]
kind = "button"
id = "save"
transition = "200ms ease-out"                                  # สีค่อย ๆ เปลี่ยนเมื่อสถานะเปลี่ยน
animation = "pulse 1.5s infinite"                              # สีเคลื่อนไหวเอง: blink pulse fade-in หรือ @keyframes
states = { hover = "background: #0b5d43", pressed = "color: #ffcc00" }   # = CSS #save:hover { } ...
```

`animation` ของ CSS: `ชื่อ เวลา [รอก่อนเริ่ม] [easing] [จำนวนรอบ | infinite] [alternate]` — สำเร็จรูป `blink`
`pulse` `fade-in` หรือ `@keyframes ชื่อ { from { } 50% { } to { } }` ใน theme.css (ขยับได้เฉพาะสีและ `border-width`
เพราะ control ของ Windows หมุนหรือโปร่งใสไม่ได้) ใช้กับปุ่ม ช่องติ๊ก radio ช่องกรอก slider progress label แท็บ (ทีละแท็บ) และ list (ทีละแถว เช่นแถวที่เลือกค่อย ๆ เปลี่ยนสี)

เงาและไล่สี (แบบ style ของ ImageStyler) ใช้ได้ทั้งใน theme.css, แท็บ Style และ Theme Editor:

```css
button.glass { background: linear-gradient(to bottom, #34c08f, #0e5c41); box-shadow: 0 3px 6px rgba(0,0,0,.35); }
window       { background: linear-gradient(160deg, #ffffff, #e8f1ee); }   /* label, group โปร่งใสให้เห็นพื้น */
```

สถานะ: `hover` `pressed` `focus` `disabled` `checked` `selected` (แท็บที่เลือก, แถวที่เลือกของ list) — ลำดับชั้น: ธีม → `theme.css` → class → ค่าของ control
(Properties) → ค่าตามสถานะของ control; codegen ส่ง `#id:state { }` ทั้งหมดให้ `phai_ui::theme::set_state_rules`
**ธีมที่โปรแกรมเลือกเอง** (สว่าง/มืด/สีที่ผู้ใช้ตั้งใน Options): `phai_ui::theme::set_program(theme)` แล้ว
`phai_ui::win::retheme_all()` — หน้าต่างที่เปิดทีหลังจะไม่เอา theme.css ของฟอร์มกลับมาทับ (โค้ดที่ Studio สร้างเรียก
`theme::set_from_form`, ตัวเฝ้าไฟล์ธีมของ debug build ก็เช่นกัน); `theme::windows_dark()` บอกว่า Windows ตั้งแอปเป็นโหมดมืดไหม;
`theme::resolve_color("var(--x)")` อ่านสีจากธีมตอนนี้ ในโหมดเงียบของเทสต์ `PHAI_COLOR_ANSWERS="#ff8800|..."` ตอบ ColorDialog
แทนคน (เหมือน `PHAI_FILE_ANSWERS`)

แท็บ Style แสดงค่าจริงของแต่ละ property ในสถานะที่เลือก (ตั้งเองเป็นตัวหนา) พร้อมที่มา เช่น
"มาจาก button.primary:hover ในธีม บรรทัด 40", แสดง control บนฟอร์มในสถานะนั้น, และปุ่ม "ส่งไปที่ธีม" ย้ายทุกค่าเป็น
`kind.class { }` / `kind.class:hover { }` ต่อท้าย theme.css แล้วให้ control ใช้ class นั้นแทน

## ตัวตรวจสด (Live Inspector) — F12 ในโปรแกรมที่รันอยู่

โปรแกรมที่ build แบบ debug: กด **F12** (หรือ Ctrl+Shift+I) ในหน้าต่าง → ตัวตรวจเปิดข้างหน้าต่าง (`phai_ui::inspect`)

- **ชี้เลือก** แล้วคลิก control ในหน้าต่าง (กรอบสีฟ้าบอกว่าตัวไหน, Esc เลิก) หรือเลือกจากรายการ
- **ลุคทีละสถานะ** (ปกติ hover pressed focus disabled checked selected): พิมพ์แล้ว control ในโปรแกรมเปลี่ยนทันที และแสดงสถานะนั้นให้ดู
  แต่ละค่าบอกที่มา (`own :hover`, `button.primary:hover · phai:light`)
- **ข้อความ, Enabled, Visible** และ property ใน `phai_ui::props::NAMES` (เช่น `tooltip`, `read_only`)
- **เก็บลงฟอร์ม** เขียนเฉพาะบรรทัดของ control นั้นใน `.phf` (คอมเมนต์และบรรทัดอื่นคงเดิม): ลุคสถานะปกติ → `back_color`
  `fore_color` `border_color` `radius` `bold` `border_width` `gradient` `shadow` `accent_color` `icon_color`; สถานะอื่น → `states = { }`
- **ย้อนทั้งหมด** คืนลุค ข้อความ Enabled/Visible ตอนเปิดตัวตรวจ
- Phai Studio ที่เปิดฟอร์มนั้นอยู่ โหลดฟอร์มใหม่เมื่อสลับกลับมา (Undo ได้) และเขียน `_ui.rs` ใหม่ให้รอบต่อไป
- โค้ด `.rs` ของโปรแกรมไม่ถูกแตะ; build แบบ release ไม่มีตัวตรวจ (codegen ใส่ `#[cfg(debug_assertions)] phai_ui::inspect::attach(...)`)

## โปรแกรมในถาด — ฟอร์มที่เริ่มซ่อน, เมนูคลิกขวาที่เปลี่ยนตอนรัน, เมนูย่อย, คลิกข้อความแจ้ง

โปรแกรมที่อยู่ในไอคอนมุมจอ (NotifyIcon) ออกแบบเป็นฟอร์มได้ทั้งหมด — ตัวอย่างเต็ม: `apps/sample/src/tray_window.phf`
(`phai-sample --tray`)

```toml
[form]
name = "TrayWindow"
title = "Phai Tray"
size = [360, 140]
start_hidden = true          # สร้างหน้าต่าง เรียก loaded แต่ไม่แสดง: ไม่มีปุ่มบนแถบงาน ไม่กะพริบ

[[control]]
kind = "contextmenu"
id = "tray_menu"
items = [
  "open_window | Open",
  "-",
  "my_id | My ID and password | hidden",          # ซ่อนไว้จนโค้ดสั่งแสดง
  "end_session | End remote session | hidden",
  "-",
  "language | Language",                          # มีบรรทัดย่อหน้าอยู่ใต้ = เมนูย่อย (MF_POPUP)
  "  english | English | checked",
  "  thai | Thai",
  "pretend | Pretend a session | check_on_click",  # คลิกแล้วติ๊กกลับไปมาเอง
  "-",
  "exit | Exit | Ctrl+Q",
]
[control.events]
opening = "tray_menu_opening"                     # ก่อนเมนูขึ้นทุกครั้ง: ที่สำหรับซ่อน/ติ๊ก/ทำเป็นสีเทา

[[control]]
kind = "notifyicon"
id = "tray"
text = "Phai Tray"
context_menu = "tray_menu"
[control.events]
double_click = "open_window"
balloon_click = "notice_clicked"                  # BalloonTipClicked (NIN_BALLOONUSERCLICK)
balloon_closed = "notice_gone"                    # BalloonTipClosed: หมดเวลา หรือกด X (NIN_BALLOONTIMEOUT)
```

- **`start_hidden`** (Properties > Window Style > StartHidden): `run`/`create`/`show` สร้างหน้าต่าง เรียก `loaded` แล้วไม่แสดง
  โปรแกรมอยู่ใน NotifyIcon; `ui.show_window()` แสดงครั้งแรกตามฟอร์ม (`maximized` ด้วย) แล้วเรียก `shown` ครั้งเดียว
  (event `shown` ของฟอร์มที่เริ่มซ่อนจึงมาตอนแสดงครั้งแรก ไม่ใช่ตอนสร้าง); `show_dialog`/`show_dialog_for` แสดงเอง;
  `ui.hide()` ซ่อนอีกได้ — ปุ่มปิดให้ซ่อนแทนปิด: `closing` → `e.cancel(); ui.hide();`
- **บรรทัดของ contextmenu** แบบเดียวกับเมนูบาร์ (`bars`): `ชื่อ | ข้อความ` แล้วต่อด้วย (ลำดับใดก็ได้) `checked`, `check_on_click`,
  `disabled`, `hidden`, ชื่อ glyph (`SAVE`), ปุ่มลัดที่แสดงขวา (`Ctrl+Q`); `-` เส้นคั่น; บรรทัดที่มีบรรทัดย่อหน้า (2 ช่อง)
  อยู่ใต้ = เมนูย่อย ซ้อนได้หลายชั้น — `Language` (ข้อความอย่างเดียว) หรือ `language | Language` (ตั้งชื่อไว้ให้โค้ดซ่อน/ทำสีเทาได้)
  หัวข้อเมนูย่อยไม่ใช่เมธอด; รายการอื่น `ชื่อ` คือเมธอดที่ทำงานเมื่อเลือก และเป็นชื่อที่โค้ดใช้เรียกรายการ (snake_case)
  designer: Properties > Items (หรือ Tasks > Edit Items) แก้เป็นข้อความ บรรทัดคงย่อหน้าไว้; Import WinForms นำ `DropDownItems`,
  `Checked`, `CheckOnClick`, `Enabled = false`, `Visible = false` มาเป็นบรรทัดแบบนี้
- **เปลี่ยนรายการตอนรัน** (ฟอร์มที่มี contextmenu ได้เมธอดเหล่านี้): เมนูสร้างใหม่ทุกครั้งที่เปิด (`phai_ui::popup`) หลัง
  event `opening` — สิ่งที่ตั้งใน `opening` จึงมีผลกับเมนูที่กำลังจะขึ้น

  ```rust
  fn tray_menu_opening(&mut self, ui: &TrayWindowUi) {
      ui.set_menu_item_visible("my_id", self.online);           // Visible
      ui.set_menu_item_visible("end_session", self.connected);
      ui.set_menu_item_checked("thai", phai_ui::text::is_thai()); // Checked
      ui.set_menu_item_enabled("exit", !self.busy);              // Enabled
  }
  ```

  `ui.menu_item_visible/checked/enabled("ชื่อ")` อ่านค่า (ที่โค้ดตั้ง หรือค่าในฟอร์ม); ค่าที่ตั้งจำไว้จนหน้าต่างปิด ใช้กับทุก
  contextmenu ของหน้าต่างที่มีรายการชื่อนั้น — เส้นคั่นที่จะอยู่หัว/ท้ายเมนูหรือติดกันเพราะรายการข้าง ๆ ถูกซ่อนจะไม่แสดง
  เมนูย่อยที่รายการถูกซ่อนหมดก็ไม่แสดง; บนเว็บ (phai-web) มีเมธอดชุดเดียวกัน
  (`set_item_checked`/`set_item_enabled` ของเดิมเป็นของเมนูบาร์และ toolbar; บนเมนูบาร์ `hidden` = ไม่ใส่รายการนั้น)
  `ui.set_item_text("ชื่อ", "ข้อความ")` เปลี่ยนคำของรายการบนเมนูบาร์ตอนรัน (คีย์ลัดหลัง Tab คงไว้) เช่น "Select Top 200 Rows"
  ตามค่าที่ผู้ใช้ตั้ง — `relabel()` สร้างเมนูใหม่จากฟอร์ม ต้องตั้งอีกครั้งหลังจากนั้น
- **ข้อความแจ้งของไอคอน**: `ui.tray.show_balloon_tip("Phai Tray", "มีข้อความใหม่")` (ShowBalloonTip) — คลิกที่ข้อความ →
  `balloon_click`, หายไปเองหรือกด X → `balloon_closed`
- **Explorer เริ่มใหม่** (ล่มแล้วขึ้นใหม่ หรือถูกปิดเปิด): ไอคอนมุมจอของทุกโปรแกรมหายหมด — ฟอร์มที่มี notifyicon ฟัง
  `TaskbarCreated` (`phai_ui::components::taskbar_created()`) แล้วใส่ไอคอนทุกตัวของโปรแกรมกลับ (`add_all_again`) ด้วยข้อความ
  แสดง/ซ่อน และรูปตอนนั้น (`set_text`, `set_visible`, `set_icon` จำค่าไว้); Windows ส่งข้อความนี้ถึงหน้าต่างชั้นบนทุกบาน
  รวมที่ซ่อนอยู่ (`start_hidden`) และที่มีเจ้าของ (`show_in_taskbar = false`) — **ไม่ถึงหน้าต่างลูก**: notifyicon บนฟอร์ม MDI child
  หรือ user control จะกลับมาก็ต่อเมื่อมีฟอร์มชั้นบนที่มี notifyicon อยู่ในโปรแกรมด้วย; โปรแกรมที่สิทธิ์สูงกว่า Explorer
  (administrator, LocalSystem) ได้ยินเพราะ `NotifyIcon::new` เปิดทางให้ข้อความนี้ (`ChangeWindowMessageFilterEx`)

## หน้าเว็บในหน้าต่าง — control `browser`

```toml
[[control]]
kind = "browser"
id = "page"
url = "https://example.com/"
bounds = [0, 0, 640, 480]
anchor = "left top right bottom"
```

**เครื่องยนต์ของไผ่ก่อน** (2026-12-06, คำขอของ phai-browser, docs/webview.md): ถ้าเครื่องมี **Phai Web Runtime**
(ตัวติดตั้งของมันวางไว้ที่ `%ProgramFiles%\Phai\WebRuntime\` หรือ `%LOCALAPPDATA%\Phai\WebRuntime\`, หรือ `PHAI_WEB_RUNTIME`)
หน้าเว็บวาดด้วยเครื่องยนต์ของไผ่ (Servo กับ patch ของไผ่: เลขไทย `@counter-style` ฯลฯ) เป็นโปรเซสแยก ไม่ต้องเปิด feature ใด
โปรแกรมไม่โตขึ้น `window.chrome.webview.postMessage` จากหน้าเว็บมาถึงเหมือนเดิม เพิ่ม `phai_ui::browser::eval(h, script, done)`
และ `post(h, text)` (ส่งข้อความเข้าหน้า), `engine(h)` บอกว่าใครวาด (`"phai"` / `"edge"`) cookie ของแต่ละโปรแกรมแยกกันที่
`%LOCALAPPDATA%\Phai\WebRuntime\profiles\<ชื่อโปรแกรม>` ไม่มี runtime (หรือตั้ง `PHAI_WEB_ENGINE=edge`) จึงใช้ WebView2 แบบเดิม:

แสดงหน้าเว็บด้วย Microsoft Edge WebView2 (เหมือน control WebView2 ของ WinForms) ในโค้ด: `ui.page.navigate(url)`
`ui.page.url()` `ui.page.reload()` `ui.page.go_back()` และ `ui.page.ready()` (เริ่มแสดงได้แล้วหรือยัง)
`ui.page.allow_certificate_errors_for(host)` ยอมรับใบรับรองที่เซิร์ฟเวอร์ทำขึ้นเองเฉพาะ host นั้น แทนหน้าคำเตือน
(สำหรับโปรแกรมที่คุยกับเซิร์ฟเวอร์ของตัวเองในสำนักงาน host อื่นยังตรวจตามปกติ)

- ต้องเปิดคุณสมบัติ `browser` ของ phai-ui ใน `Cargo.toml` ของโปรแกรม:
  `phai-ui = { git = "...", rev = "...", features = ["browser"] }` ถ้าไม่เปิด โปรแกรมยัง compile ได้ และ control
  จะบอกในตัวมันว่าแสดงหน้าเว็บไม่ได้
- ตอนรันต้องมี `WebView2Loader.dll` อยู่ข้างโปรแกรม (โหลดตอนรันจากโฟลเดอร์ของโปรแกรมเท่านั้น) และเครื่องต้องมี
  WebView2 Runtime (Windows 10/11 มีมาแล้ว) ถ้าไม่มี control บอกเหตุผลแทนหน้าเว็บ โปรแกรมไม่ล้ม
- หน้าเว็บเริ่มหลังหน้าต่างเปิดแล้ว ไม่ใช่ระหว่างสร้างฟอร์ม ข้อมูลของหน้าเว็บ (cookie, cache) เก็บที่
  `%LOCALAPPDATA%\<ชื่อโปรแกรม>\WebView2` เพราะข้างโปรแกรมใน Program Files เขียนไม่ได้
- ใน designer จะเห็นแค่กรอบกับที่อยู่ ไม่เปิดหน้าเว็บจริง; ในเว็บ (PWA) เป็น `<iframe>`

## กราฟ — control `chart`

```toml
[[control]]
kind = "chart"
id = "sales"
text = "ยอดขายรายเดือน"
chart_type = "column"
items = ["เดือน, ยอดขาย, ต้นทุน", "ม.ค., 120, 80", "ก.พ., 150, 95", "มี.ค., 135, 90"]
bounds = [12, 12, 470, 260]
```

กราฟของตารางใน `items`: บรรทัดละแถว คั่นด้วยจุลภาค (หรือ tab) บรรทัดแรกคือหัวคอลัมน์ — ชื่อหมวด แล้วชื่อแต่ละชุดข้อมูล
`text` คือชื่อกราฟด้านบน วาดด้วย GDI+ เส้นและวงกลมขอบเรียบ ชี้เมาส์แล้วเห็นค่าในกล่อง (เหมือน control Chart ของ WinForms)

- `chart_type`: `column` แท่งตั้ง (ค่าเริ่มต้น) `bar` แท่งนอน `line` เส้น `area` พื้นที่ `pie` วงกลม `doughnut` โดนัท (รวมอยู่กลาง)
  `candlestick` แท่งเทียน — หัวคอลัมน์ `วัน, เปิด, สูงสุด, ต่ำสุด, ปิด` แท่งเขียวเมื่อปิดสูงกว่าเปิด แดงเมื่อต่ำกว่า
  `compass` หน้าปัดเข็มทิศ (คำขอของโปรเจกต์ลูกค้า 2026-12-06, แบบหน้าจอลมเดิม): 0-360 N ด้านบน หมุนตามเข็มนาฬิกา ขีดทุก 10 องศา
  เข็มละชุดข้อมูลจาก **แถวสุดท้าย** (ขณะนั้น เฉลี่ย 2 นาที เฉลี่ย 10 นาที) ชุดที่ไม่มีค่าไม่มีเข็ม (ไม่ชี้ 0) กลางวงเป็นทิศของเข็มแรก
  สามหลัก `007°` ตัวใหญ่ ใต้ลงมาเป็นป้ายของแถวสุดท้าย (โปรแกรมใส่ความเร็ว: `ui.dial.add_point("5.31 kn", &[7.0, 15.0, 352.0])`)
  `sectors = "120-200"` แรเงาช่วงทิศ (หลายช่วงคั่นด้วยจุลภาค `350-10` ข้ามทิศเหนือได้) ตัวอักษรทิศมาจากคำแปลของโปรแกรม (`N` `E` `S` `W`)
  `windrose`: แต่ละแถวคือการวัดหนึ่งครั้ง `เวลา, ทิศ, ความเร็ว` (ใช้ `max_points` เป็นช่วงเวลาที่นับ) `directions` 16 หรือ 36 ช่อง
  (ช่องเหนืออยู่กลาง 0° ทิศ 359 กับ 001 จึงอยู่ช่องเดียวกัน) แต่ละช่องซ้อนตามความเร็ว `speed_bins = "5, 10, 20"` ยาวตามร้อยละของเวลา
  ลมต่ำกว่า `calm` (1) นับเป็นลมสงบ ร้อยละอยู่ในคำอธิบาย (`Calm` แปลได้) ทั้งสองแบบกลมเสมอเมื่อย่อขยาย และวาดหน้าปัดแม้ยังไม่มีข้อมูล
  `speed_bins = "beaufort"` = มาตราโบฟอร์ตเป็นนอต (ลมสงบต่ำกว่า 1 แล้ว 1-4, 4-7 ... 56-64, > 64 แบบหน้า WIND ROSE เดิม)
  สีของช่วงความเร็วไล่จากเย็น (ช้า) ไปร้อน (เร็ว) กี่ช่วงก็ได้; มีที่พอ คำอธิบายเป็นแนวตั้งด้านขวา (หัวข้อ = ชื่อชุดความเร็ว เร็วสุดอยู่บน
  แล้ว `Calm: 2%`) ไม่พอเป็นแถวด้านบน
  `windsock` ถุงลมบนลานจอดเฮลิคอปเตอร์ (แบบหน้า "WIND SOCK (INSTANT)"): แปดเหลี่ยมเขียวขอบเทา วงเหลือง ตัว H หมุนตาม
  `heading` (องศา) ถุงลมลายส้มขาวชี้ไปทางที่ลมพัดไป (ตรงข้ามกับทิศของแถวสุดท้าย) ยาวเต็มที่ 10 นอต ลมเบาเหลือ 0.6 ไม่มีทิศ = ไม่มีถุง
- ชื่อในแถวแรกของ `items` (หมวดและแต่ละชุด) ผ่านคำแปลของโปรแกรม **ทีละชื่อ** (`set_data_heads(h, &[t("Time"), t("Wind 1")], ...)`)
  และอยู่ใน `TEXTS` ทีละชื่อ เทสต์คำแปลของโปรเจกต์จึงจับได้เมื่อลืมแปล (คำขอของโปรเจกต์ลูกค้า 2026-12-06)
- `legend` (true): สีและชื่อของแต่ละชุดด้านบน (ข้างวงกลมสำหรับ pie/doughnut พร้อมเปอร์เซ็นต์)
- `legend_docking` (`top`): ที่ของคำอธิบาย `top` ด้านบน `right` แนวตั้งด้านขวา `bottom` ด้านล่าง
  `legend_align` (`start`): ชื่อชิดต้น `center` กลาง `end` ชิดท้าย (ด้านขวา: บน กลาง ล่าง) · `legend_columns` (0): แบ่งชื่อเป็นกี่คอลัมน์
  กว้างเท่ากัน 0 = เรียงต่อกันแล้วขึ้นแถวใหม่ (ด้านขวา: คอลัมน์เดียว) ชื่อนับพันก็กินที่ไม่เกินหนึ่งในสามของกราฟ
- `markers` (false): ทุกจุดของเส้น/พื้นที่มีเครื่องหมาย ชุดละรูป (วงกลม สามเหลี่ยม สี่เหลี่ยม สามเหลี่ยมคว่ำ ข้าวหลามตัด) แยกได้แม้พิมพ์ขาวดำ
  จุดเล็กตามระยะห่างของจุด (1.5-3 px) เส้นบาง 1 px เมื่อจุดห่างกันไม่ถึง 16 px
  `scatter` จุดกระจาย: คอลัมน์แรกเป็นตัวเลข (แกน X เป็นค่า ไม่ใช่หมวด) · `bubble` จุดกระจายที่วงใหญ่ตามค่า:
  คอลัมน์ถัดจากแต่ละชุดคือขนาด (`น้ำหนัก, ส่วนสูง, ขนาด` = ชุดเดียว) พื้นที่วงตามค่า ใหญ่สุด 24 px ขนาดอยู่ในกล่องค่าด้วย · `gauge` หน้าปัดครึ่งวง เข็มชี้ค่าล่าสุดของชุดแรก
  ระหว่าง `y_min` ถึง `y_max` ช่วงสีจาก `reference_lines` · `radar` ใยแมงมุม แกนละหมวด ชุดละรูป · `heatmap` ตารางสี
  · `states` แถบสถานะตามเวลา (ไทม์ไลน์): แถว `เวลา, สถานะ` ทุกครั้งที่สถานะเปลี่ยน แถวสุดท้ายคือเวลาล่าสุดที่รู้ สถานะเป็นเลขจาก 0 ใช้สีของ `palette` ตามเลข
    เวลาเป็นวินาที (เกินหนึ่งวันอ่านเป็นนาฬิกา: ให้เวลาท้องถิ่น) หรือ `hh:mm[:ss]`; คลิกหรือลากบนแถบย้ายเคอร์เซอร์และเกิด `point_clicked`
    ทุกครั้ง โปรแกรมอ่านเวลาจาก `ui.ชื่อ.cursor_time()` และตั้งด้วย `set_cursor_time(Some(t))`; `zoom_to(from, to)` เลือกช่วงเวลาที่แสดง
    (เป็นเวลา ไม่ใช่ลำดับแถว) ล้อเมาส์ซูมรอบเมาส์เมื่อ `zoom = "x"`; เวลาใต้แถบเป็น ชม:นาที ที่เวลากลมๆ เท่าที่พอดีไม่ทับกัน
    · `hover_grow` (ทุกชนิด): จำนวนพิกเซลที่กราฟขยายลงเมื่อเมาส์อยู่บนมัน วาดทับสิ่งที่อยู่ข้างล่าง ออกแล้วหดกลับ (ลากออกไปค้างไว้จนปล่อยปุ่ม)
  แถวคือหมวด คอลัมน์คือชุด สีไล่ตามค่า ตัวเลขในช่องเมื่อมีที่พอ
- `y_min` `y_max` `y_step` (ว่าง = ตามข้อมูล): แกนค่าตายตัว เช่น `"0"` `"20"` `"2"` ค่าที่เกินวาดชิดขอบ
  ระยะที่เล็กเกินจนเกิน 200 เส้นไม่ถูกใช้ (ชื่อเก่า `value_min` `value_max` `value_step` ยังอ่านได้ เป็น `y_*` เมื่อบันทึก)
- **แกน** `x_` `y_` และ `y2_` (แกนขวา) แต่ละแกนมี `min` `max` `step` `minor_step` (ขีดย่อย) `title` (ชื่อแกน แกน Y เขียนตั้งขึ้น)
  `format` (`0.0` `#,##0` `0%` `฿#,##0` `0.0 kn` `000°` `HH:mm`) `labels` (คำแทนตัวเลข `"0=N, 90=E, 180=S, 270=W"`)
  (`x_format = "HH:mm"` กับหมวดที่เป็นเวลา เช่น `18:52:05`: ชื่อใต้แกนเป็นนาทีเต็มเท่านั้น ไม่มีวินาที)
  `reversed` `log` `grid` (`solid` `dash` `dot` `none`; แกน Y ทึบ แกน X ไม่มี) `minor_grid` `visible` `crossing` (อีกแกนตัดที่ค่านี้ เช่น 0)
  `label_angle` (45 หรือ 90 เมื่อชื่อหมวดยาว) — ใน Properties อยู่ในหมวด แกน X แกน Y แกน Y2 (ขวา)
- **ทั้งกราฟ**: `subtitle` บรรทัดที่สอง `title_align` (`left` `center` `right`) `palette` (`bright` `pastel` `earth` `gray` หรือรายการสี)
  `plot_back_color` สีพื้นในกรอบที่วาด `empty_text` ข้อความตอนไม่มีข้อมูล `legend_title` `legend_values` (ค่าล่าสุดต่อท้ายชื่อ)
  `tooltip_format` รูปแบบตัวเลขในกล่องค่าตามเมาส์ (แบบ `y_format`: `0.0 kg` `#,##0`; ว่าง = แบบแกน Y)
- **หน้าตาของกล่องกราฟมาจาก CSS** (หน้าตาคือ CSS: ธีมตั้งให้ทุกกราฟทีเดียว หรือตั้งทีละกราฟใน Properties ซึ่ง Studio เขียนเป็น `#id { }`):
  `padding` (Padding) ระยะขอบใน แทน 12 px ปกติ (0 = ปกติ) · `border-width` `border-color` `border-radius` (Border width, BorderColor,
  มุมมน) เส้นรอบกราฟและมุมมน บน Windows กราฟวาดเอง (นอกมุมเป็นสีหน้าต่าง) บนเว็บเบราว์เซอร์วาด · ฟอนต์ของกราฟ `font-family`
  `font-size` `font-weight` (FontFamily, Font, Bold) ชื่อกราฟเป็นตัวหนาของฟอนต์เดียวกัน · `transition` (Transition) กราฟค่อย ๆ โต
  จากศูนย์ในเวลานี้ ตอนขึ้นจอครั้งแรกและเมื่อได้ตารางหรือชนิดใหม่ (`add_point` ไม่โต เลื่อนไปตามเดิม) แกนอยู่นิ่ง ไม่โตเมื่อ Windows
  ปิด "Animation effects" หรือเบราว์เซอร์บอก `prefers-reduced-motion` และไม่โตใน designer ของ Studio · เช่น
  `chart { padding: 16px; border-width: 1px; border-radius: 8px; font-family: Tahoma; transition: 400ms ease-out }`
  ธีมมาตรฐาน `phai:light` / `phai:dark` ตั้ง `chart { transition: 400ms ease-out }` ไว้แล้ว (`transition: none` = นิ่ง)
- **แท่งและพื้นที่**: `stacked` (`none` `stacked` `percent` = รวม 100%) `bar_width` (0.1-1) `bar_corner` (พิกเซล 0 = เหลี่ยม)
- **วงกลมและโดนัท**: `pie_start` (องศาจากด้านบน) `pie_clockwise` `hole_size` (0-0.95) `pie_labels` (`none` `inside` `outside` มีเส้นโยง)
  `pie_format` (`percent` `value` `name` `name_percent` `name_value`) `explode` (ชื่อชิ้นที่ดึงออก) `others_below` (`5%` ชิ้นเล็กรวมเป็น "อื่น ๆ")
  `center_text` (ว่าง = ผลรวม)
- **แท่งเทียน**: `up_color` `down_color` `hollow` (ขึ้น = กลวง) `volume` (คอลัมน์ที่ห้าเป็นแท่งด้านล่าง)
- `reference_lines`: เส้นและแถบที่ค่าคงที่ คั่นด้วย `;` — `"30 red ห้ามบิน; 20-30 #fde68a เฝ้าระวัง; y2 50; x 11:00-12:00 ประชุม"`
  (ค่า หรือช่วง `ต่ำ-สูง` แล้วสี แล้วข้อความ; ขึ้นต้นด้วย `x` หรือ `y2` เพื่อเลือกแกน)
- **แต่ละชุดข้อมูล** `[[control.series_props]]` ตารางละชุดตามลำดับคอลัมน์ ช่องที่ไม่ได้ใส่ = ตามกราฟ:
  `type` (กราฟผสม: ชุดหนึ่งแท่ง อีกชุดเส้น) `color` `width` `dash` (`solid` `dash` `dot` `none`) `smooth` `step` `marker`
  (`auto` `none` `circle` `triangle` `square` `triangle_down` `diamond` `cross`) `marker_size` `fill` `opacity` `axis` (`y2` = แกนขวา) `show_values` `value_format`
  `visible` `legend_text` (แปลได้) `empty` (`join` ลากต่อ `gap` เว้นช่อง `zero`) `trend` (`linear` เส้นแนวโน้ม `average 5` ค่าเฉลี่ยเคลื่อนที่)
  ใน Studio: smart tag **Edit Series...** ตั้งทีละชุด
  ```toml
  [[control.series_props]]
  color = "#ef4444"
  width = "2"

  [[control.series_props]]
  axis = "y2"
  type = "column"
  ```
- **ตอนรัน**: `zoom` (`x` `y` `xy` `none`) ลากเลือกหรือหมุนล้อเมาส์เพื่อขยาย ลากด้วยปุ่มกลางหรือ Ctrl เพื่อเลื่อน ดับเบิลคลิกหรือ Esc
  กลับทั้งหมด · `crosshair` เส้นกากบาทตามเมาส์พร้อมค่าบนแกน · คลิกชื่อในคำอธิบายซ่อน/แสดงชุดนั้น · `chart_menu` (true) คลิกขวา:
  คัดลอกภาพ คัดลอกข้อมูล บันทึก PNG / SVG / CSV (มี BOM, Excel อ่านไทยได้) พิมพ์ แสดงทั้งหมด · Ctrl+C คัดลอกภาพ (Windows)
  ข้อมูลเป็นแสนจุดถูกย่อให้เหลือตามพิกเซล (ค่าต่ำสุดและสูงสุดของแต่ละพิกเซลยังอยู่) เมื่อจุดใหม่เข้ามาระหว่างขยาย ส่วนที่ดูอยู่เลื่อนตาม
- `wrap` (ว่าง): ค่าที่วนรอบ `"360"` สำหรับทิศ — เส้นที่ข้ามทิศเหนือออกขอบบนแล้วเข้าขอบล่าง (ทางที่สั้นกว่า) ไม่ลากยอดแหลมทั่วกราฟ
  แกน 0 ถึง 360 ทีละ 90 ถ้าไม่ได้ตั้ง; `value_min = "-180"` ให้ทิศเหนืออยู่กลาง (ตัวเลขแกนวนตาม: -90 เขียนเป็น 270)
  ค่าที่เกินรอบ (370, -20) ถูกวางในรอบเดียวกัน (คำขอของโปรเจกต์ลูกค้า 2026-12-06: กราฟทิศลมย้อนหลัง 2 ชั่วโมงของหน้าจอเดิมเป็นยอดแหลมเต็มกราฟ)
- ชื่อหมวดที่เป็นเวลา (`11:05`, `11:05:30`, `2026-12-06 11:05`) แสดงที่เวลาลงตัว (ทุก 1 2 5 10 15 30 วินาที/นาที ชั่วโมง... ตามที่ที่มี)
  พร้อมขีดใต้แกน ข้ามเที่ยงคืนได้ (`phai_chart::time_marks`)
- สีชุดข้อมูล: ชุดแรกคือ accent ของธีม สีถัดไปที่ใกล้ accent เกินไป (ธีมสีน้ำเงินกับชุดที่สองสีน้ำเงิน) ถูกข้าม สองชุดจึงไม่เหมือนกัน
- `max_points` (0): ข้อมูลสด — เพิ่มจุดด้วย `ui.price.add_point("10:31", &[101.25])` เก็บแค่จุดล่าสุดตามจำนวนนี้ 0 = เก็บทั้งหมด
- ในโค้ด: `set_data(&rows)` `set_data_text(text)` `set_type("line")` `set_title(...)` `set_legend(false)`
  `phai_ui::chart::set_sectors(h, "120-200")` `set_bins(h, "5, 10, 20")` `set_calm(h, "1")` `set_directions(h, "36")`
  `set_axis(Some(0.0), Some(20.0), Some(2.0))` `set_wrap(Some(360.0))` `set_markers(true)` `set_legend_docking("right")`
  `highlight(Some(k))` (ชี้หมวดที่ k เหมือนเอาเมาส์วาง) `clear()`
  ทุกค่าข้างบนตั้งด้วยชื่อเดียวกับใน `.phf`: `ui.speed.set("reference_lines", "15 #ef4444 Limit")` `set_series(1, "axis", "y2")`
  (คืน false เมื่อไม่รู้จักชื่อ) และ `zoom_to(from, to)` `reset_zoom()` `zoomed()` `show_series(k, on)` `series_shown(k)`
  `export_png(path)` `export_svg(path)` `export_csv(path)` `csv()` `copy()` `print()` — เหมือนกันทั้ง Windows และเว็บ
  (บนเว็บ `export_*` ดาวน์โหลดเป็นไฟล์ชื่อนั้น) อ่านข้อมูลด้วย `value(index, series)` `label(index)` `series_name(k)`
- เหตุการณ์ (เฉพาะที่ผู้ใช้ทำ ไม่ใช่ที่โค้ดสั่ง): `point_clicked` (`e.series` `e.index` ของจุด แท่ง หรือชิ้นที่คลิก) `zoom_changed`
  (ขยาย เลื่อน หรือกลับทั้งหมด) `series_toggled` (`e.index` ชุดที่ถูกซ่อน/แสดงจากคำอธิบาย) เหมือนกันบน Windows และเว็บ
  ```toml
  events = { point_clicked = "sales_point_clicked" }
  ```
  ```rust
  fn sales_point_clicked(&mut self, ui: &MainWindowUi, e: &PointEventArgs) {
      let v = ui.sales.value(e.index, e.series);
      ui.status.set_text(&format!("{} {}: {v}", ui.sales.label(e.index), ui.sales.series_name(e.series)));
  }
  ```
- ใน designer เห็นกราฟจริงจากข้อมูลใน `items` (Edit Data... และ Edit Series... ใน smart tag) ในเว็บ (PWA) วาดด้วย canvas เหมือนกัน

## การพิมพ์ — component `printdocument`

```toml
[[control]]
kind = "printdocument"
id = "report"
document_name = "Price list"
events = { print_page = "draw_page" }
```

```rust
fn draw_page(&mut self, ui: &MainWindowUi, e: &phai_ui::print::PrintPageEventArgs) {
    let m = e.margin_bounds;                 // ร้อยส่วนของนิ้ว จากมุมกระดาษ
    e.set_font("Segoe UI", 16, true, false);
    e.draw_text(&format!("หน้า {}", e.page), m.x, m.y);
    e.set_has_more_pages(e.page < 3);        // มีหน้าต่อไปไหม
}
// ที่ไหนก็ได้: ui.report.print_preview();  ui.report.print_dialog();  ui.report.page_setup();
```

## ผูกข้อมูล — component `bindingsource` และ `data_binding`

```toml
[[control]]
kind = "bindingsource"
id = "people"
bind = { database = "main", table = "customers", columns = ["id", "name", "vip"], keys = ["id"] }  # หรือ fields = "name, vip"
events = { position_changed = "moved" }

[[control]]
kind = "edit"
id = "name_box"
data_binding = "people.name"
```

`ui.people.move_next()`, `ui.people.add_new()`, `ui.save_people()` — ค่าที่พิมพ์ใน control กลับเข้าแถวเอง; save ทำใน transaction เดียว (`Connection::transaction`) พังกลางทาง = ไม่บันทึกอะไรเลย; สองคนแก้แถวเดียวกัน: อ่านแถวที่แก้/ลบอีกครั้งใน transaction (MySQL/PostgreSQL `FOR UPDATE`) ช่องที่เราแก้ถูกคนอื่นแก้ไปแล้ว หรือแถวหายไป หรือแถวที่จะลบถูกแก้ = ไม่บันทึก error ขึ้นต้นด้วย `phai_data::SAVE_CONFLICT` (เว็บได้ 409); คนอื่นแก้ช่องอื่นของแถว = เก็บของทั้งคู่

## Data grid — ค่าของแต่ละคอลัมน์ (`column_props`)

แบบ GridColumn ของ DevExpress — ตารางละช่องตามลำดับ `columns` ช่องที่ไม่ใส่คือค่าเริ่มต้น

```toml
[[control]]
kind = "grid"
id = "orders"
columns = [["Name", 160], ["Paid", 60], ["Amount", 120]]
alternate_row_color = "#f4f8f6"
header_back_color = "#12855f"
header_fore_color = "#ffffff"
show_footer = true

[[control.column_props]]
sort = "asc"                 # asc / desc - เรียงตอนเปิด

[[control.column_props]]
editor = "check"             # text number date check combo (+ items = [...])
align = "center"             # left center right

[[control.column_props]]
align = "right"
format = "n2"                # n0..n6, c0..c6 (฿), p0..p6 (%), d, dt - แสดงเท่านั้น ค่าเดิมไม่เปลี่ยน
summary = "sum"              # sum count avg min max - ใต้คอลัมน์
rules = ["> 500 back=#ffe4e4 fore=#b00020", "empty back=#eeeeee row"]
```

ช่องอื่น: `visible = false`, `read_only = true`, `allow_sort = false`, `allow_size = false`, `group = true`
(จัดกลุ่มแถวตามคอลัมน์นี้ ได้คอลัมน์เดียว) — ค่าของทั้ง grid อยู่ในตาราง props: `show_column_headers`,
`column_auto_width`, `allow_add_rows`, `allow_delete_rows`, `editor_show_mode`, `enter_moves_next`,
`allow_column_moving`, `alternate_row_color`, `header_back_color`, `header_fore_color`, `row_height`,
`show_footer`, `find_panel` (`ctrl_f` `always` `off`), `find_filter`, `copy_headers`, `allow_filter` (ปุ่มกรองแบบ
Excel ที่หัวคอลัมน์ ค่าเริ่มต้น true), `header_menu` (คลิกขวาหัวคอลัมน์: เรียง กรอง จัดกลุ่ม ส่งออก Excel/PDF/CSV
ตัวอย่างก่อนพิมพ์ ค่าเริ่มต้น true)

แบ่งหน้า (paging) แบบ phpMyAdmin / DevExpress: `page_size = 25` ได้แถบใต้ตาราง — ปุ่มแรก ก่อนหน้า
ปุ่มเลขหน้า ถัดไป สุดท้าย "แถว a-b จาก n" และช่องเลือกจำนวนแถวต่อหน้า — ปุ่มเลขหน้า `page_buttons` (ค่าเริ่มต้น 7:
หน้าแรก หน้าสุดท้าย และหน้ารอบหน้าที่แสดง คั่นด้วย … เช่น `1 … 4 5 [6] 7 8 … 40`; 0 = มีแต่ลูกศร และบอกหน้าเป็นคำ)
แต่งสีใน CSS ด้วย class `pager` (ลูกศร) `pager-page` (เลขหน้า) `pager-current` (หน้าที่แสดง) `pager-gap` (…)
มีสองแบบ:

- grid แบ่งเอง: `ui.orders.fill(&rows)` เก็บทุกแถวแล้วแสดงทีละหน้า แก้ เพิ่ม ลบแถวในหน้าไหนก็จำไว้ เรียงตาม
  หัวคอลัมน์ได้ทั้งหมดทุกหน้า (กล่องค้นหาและตัวกรองคอลัมน์ดูเฉพาะหน้าที่แสดง) `all_rows()` ได้ทุกแถว
- โปรแกรมดึงเองทีละหน้า (ตารางใหญ่จนอ่านทั้งหมดไม่ไหว): ใส่ event `page_changed` grid จะไม่เก็บแถว
  กดเปลี่ยนหน้าแล้วเรียก handler — อ่าน `page()` กับ `page_size()` ดึงหน้านั้น (`LIMIT/OFFSET`) แล้ว `fill`
  และ `set_total(จำนวนทั้งหมด)`; ย้ายหน้าเองโดยไม่ยิง event ด้วย `move_to_page(0)` (เช่นเปิดตารางใหม่)

บนเว็บ (phai-web) ได้แบบเดียวกันทั้งสองแบบ ใช้โค้ดโปรแกรมชุดเดียวกัน: แถบเป็น `div.phai-pager` ใต้ตาราง
(ติดขอบล่างขณะเลื่อนแถว จอแคบขึ้นบรรทัดใหม่) ปุ่มใช้ class เดียวกับบน Windows จาก theme; `page_changed`
บนเว็บคือ event `phai-page` ของ grid — ใส่แล้วโปรแกรมดึงแต่ละหน้าเอง เหมือน Windows

```toml
[[control]]
kind = "grid"
id = "browse"
page_size = 25
page_buttons = 7

[control.events]
page_changed = "browse_page_changed"
```

ตารางหลัก-ตารางลูก: `master_detail = "orders.id = order_id"` ที่ grid ลูก — grid หลัก `orders` คอลัมน์ `id`
(หัวคอลัมน์หรือชื่อคอลัมน์ที่ผูก) = คอลัมน์ `order_id` ของ grid นี้ (ชื่อเดียวกันเขียนแค่ `orders.id`); codegen
เรียก `phai_ui::grid::set_master(lines, orders, 0, 1)` แถวใหม่ใน grid ลูกได้คีย์ของแถวหลักเอง

## User control — control ของโปรเจกต์เอง

Project > เพิ่ม User Control สร้าง `address_box.phf` ที่มี `user_control = true` ออกแบบเหมือนฟอร์มทั่วไป
แล้ววางบนฟอร์มอื่นจากกล่องเครื่องมือ:

```toml
[[control]]
kind = "usercontrol"
id = "home"
control_type = "AddressBox"
bounds = [11, 40, 300, 150]
anchor = "left top right"
on_change = "address_changed"     # เมื่อ AddressBox เรียก ui.notify_parent()
```

```rust
AddressBoxUi::with(ui.home, |a| a.street.set_text("12 Sukhumvit"));
```

บน Linux (`os/address_box_ui.rs`) ก็มี `create_in(parent, id, events)` `with` `notify_parent` เหมือนกัน: ฟอร์มเต็มแผง `parent`
ยืดตามแผง control ของมันมี id ใต้ชื่อของมันเอง (`home/street`) จึงไม่ปนกับ id เดียวกันในหน้าต่าง; `close()` เอาออก
(การวาง `kind = "usercontrol"` ในฟอร์มแม่บน Linux ยังไม่ได้: Studio ยังไม่เขียน ใช้ `create_in` จากโค้ดไปก่อน)

## โค้ดที่สร้าง

`main_window_ui.rs` — designer เขียนทั้งไฟล์ทุกครั้ง:

```rust
// สร้างโดย Phai Studio จาก main_window.phf — อย่าแก้ไฟล์นี้ แก้ในฟอร์มแทน
use phai_ui::{t, win, controls, layout::*};
use windows::Win32::Foundation::HWND;

/// control เป็น object แบบ WinForms (`phai_ui::ctl`): ui.name.text(), ui.customers.items_add(..)
/// handle ของ Windows: ui.name.hwnd() หรือ *ui.name
pub struct MainWindowUi {
    pub hwnd: HWND,
    pub name_label: phai_ui::ctl::Label,
    pub name: phai_ui::ctl::TextBox,
    pub customers: phai_ui::ctl::ListView,
    pub ok: phai_ui::ctl::Button,
    pub status: phai_ui::ctl::StatusBar,
    layout: Layout,
}

/// handler ทุกตัวที่ฟอร์มอ้างถึง — ค่าเริ่มต้นว่าง เพิ่ม handler ใหม่ในฟอร์มแล้วโค้ดผู้ใช้ไม่พัง
pub trait MainWindowEvents {
    fn ok_clicked(&mut self, _ui: &MainWindowUi) {}
    fn open(&mut self, _ui: &MainWindowUi) {}
    fn exit(&mut self, _ui: &MainWindowUi) {}
}

impl MainWindowUi {
    /// สร้างหน้าต่างและ control ทั้งหมด, ใส่ธีม, จัดวาง
    pub fn create<E: MainWindowEvents + 'static>(events: E) -> MainWindowUi { /* ... */ }

    /// แปลข้อความทุกตัวใหม่ — ตอนเปลี่ยนภาษา
    pub fn relabel(&self) { /* win::set_text(self.name_label, t("Name")); ... */ }
}

// window procedure: WM_COMMAND → เมธอดใน MainWindowEvents, WM_SIZE → layout,
// WM_DPICHANGED → ฟอนต์/ไอคอน/ตำแหน่งใหม่, อย่างอื่น → win::def (ธีม)
```

`main_window.rs` — ของผู้ใช้ สร้างโครงให้ครั้งแรกเท่านั้น:

```rust
use crate::main_window_ui::{MainWindowEvents, MainWindowUi};

pub struct MainWindow {
    // ข้อมูลของผู้ใช้
}

impl MainWindowEvents for MainWindow {
    fn ok_clicked(&mut self, ui: &MainWindowUi) {
        let name = ui.name.text();
        ui.customers.items_add(&[&name, ""]);
        ui.name.clear();
    }
}
```

**ดับเบิลคลิก control ใน designer**: ถ้าในไฟล์ผู้ใช้ยังไม่มี `fn ok_clicked(` ให้ต่อท้ายโครงเมธอดว่างใน
`impl MainWindowEvents` แล้วเปิดไฟล์ที่บรรทัดนั้น — ค้นแค่ข้อความ ไม่ parse โค้ดของผู้ใช้

## ฟอร์มของ Phai OS — `platform = "phai"`

ฟอร์มที่ `[form]` มี `platform = "phai"` ไม่ได้เป็น control ของ Windows แต่ไผ่วาดเองเป็นแก้วหยดน้ำบน Phai OS
(Phai Desktop และ Phai Server) ด้วย crate `phai-surface` (Phai License 1.0, ไม่มี Windows ไม่มี dependency, build ได้ทั้ง
Linux musl, ARM และ Windows) เจ้านายสั่งไว้ 2026-12-04: "ทุก project ต้องผ่าน phai studio เราก็แก้ไขให้ phai
studio ทำได้เหมือนๆ กับที่แกทำ"

- **`maximized = true`** ใน `[form]` (เพิ่ม 2026-12-09 สำหรับใบไผ่; เจ้านาย: "เปิดโปรแกรมมา ให้ maximized เลย"):
  Studio เขียน `pub const MAXIMIZED: bool = true;` ไว้ใน `_ui.rs` (ไม่ตั้งหรือ `false` ก็ไม่เขียน) โปรแกรมให้
  `fn maximized(&self) -> bool { MAXIMIZED }` ของ `phai_app::Program` แล้วหน้าต่างเปิดขยายเต็ม (Windows: SW_SHOWMAXIMIZED,
  Phai Desktop: `set_maximized` ของ xdg_toplevel) ย่อกลับเป็นขนาด `size` ของฟอร์ม
- **คำสั่งของระบบ ล้อเลื่อนข้าง และ Ctrl+Tab** (เพิ่มใน phai-app 2026-12-10 สำหรับเบราว์เซอร์ไผ่; เจ้านาย: "function ต่างๆ บน windows
  ... ตอบรับหมดไหม", "phai-app ถ้าเกี่ยวข้องกับ studio ก้ต้องไปบอกมันด้วย") ทุกโปรแกรมที่ทำด้วย Studio ได้ด้วย:
  - `Program::app_command(c: AppCommand) -> bool`: ปุ่มข้างเมาส์ (ย้อนกลับ/ไปหน้า) และปุ่มเบราว์เซอร์บนคีย์บอร์ด
    (`AppCommand::Back`, `Forward`, `Refresh`, `Stop`, `Search`, `Favorites`, `Home`; Windows: WM_APPCOMMAND) คืน true เมื่อทำแล้ว
    ไม่ใส่ = false = ปล่อยให้ Windows เหมือนเดิม; คำสั่งอื่น (เสียง สื่อ) เป็นของ Windows เสมอ
  - ล้อเลื่อนข้าง (ล้อเอียง สองนิ้วเลื่อนซ้ายขวาบน touchpad; WM_MOUSEHWHEEL) มาทาง `wheel_with` เป็นค่า across: ช่องที่เลื่อนได้เลื่อนเอง
    โปรแกรมได้ `Pointer::Wheel(x, y, across, 0.0)`
  - Ctrl+Tab และ Ctrl+Shift+Tab มาเป็น `Key::Ctrl('\t', shift)` (ก่อนหน้านี้หายไป) แท็บถัดไป/ก่อนหน้า
  - Alt+← / Alt+→ มาทาง `Program::alt(Alt::With(Key::Left, false, false))` อยู่แล้ว
  - ใช้จริง: `phai-browser/crates/phai-browser/src/browser.rs` (`app_command`, `alt`, Ctrl+Tab, Ctrl+1-9, Ctrl+Shift+T, Ctrl+D)
- **ลากไฟล์มาวาง, Snap layouts, โหมดมืดของ Windows, ปุ่มสื่อ** (phai-app 2026-12-10, ชุดที่ 2 ของเบราว์เซอร์ไผ่) ทุกโปรแกรมได้ด้วย:
  - `Program::takes_files() -> bool` (ไม่ใส่ = false: Windows ไม่ให้วาง) และ `Program::files_dropped(x, y, files) -> bool`
    ไฟล์ที่ลากจาก File Explorer มาวาง ณ (x, y) หน่วยของฟอร์ม (Windows: DragAcceptFiles, WM_DROPFILES)
  - หน้าต่างไม่มี title bar: ปุ่มขยายของ phai-app ตอบ Windows ว่าเป็น HTMAXBUTTON จึงขึ้น Snap layouts ของ Windows 11
    เมื่อชี้ค้าง หน้าตาปุ่มและการคลิกเหมือนเดิม (WM_NCMOUSEMOVE / WM_NCLBUTTON* ส่งกลับมาเป็นการชี้และคลิกในหน้าต่าง)
  - `phai_app::system_dark()` Windows ตั้งโหมดมืดให้แอปไหม (AppsUseLightTheme เหมือน `theme::windows_dark` ของ phai-ui)
    และ `Program::system_dark(dark) -> bool` บอกเมื่อเปลี่ยน (เฉพาะตอนเปลี่ยนจริง ไม่ใช่ทุก WM_SETTINGCHANGE)
  - ปุ่มสื่อบนแป้นพิมพ์มาเป็น `AppCommand::PlayPause`, `Play`, `Pause`, `MediaStop`, `NextTrack`, `PreviousTrack`
  - ใช้จริง: เบราว์เซอร์ไผ่ (`files_dropped`, ธีม "ตามระบบ", ปุ่มสื่อไปที่แท็บที่เล่นอยู่)
- **เมนูคลิกขวาของช่องพิมพ์ทุกช่อง** (phai-app 2026-12-10; เจ้านาย: "คลิกขวาก็ไม่ได้ ใน ช่อง url", "มันต้องได้ ทุกอย่าง ทุก ฟังก์ชั่นใน windows"):
  คลิกขวาบน `edit` หรือ `textarea` ขึ้นเมนูแบบ Windows: ตัด คัดลอก วาง ลบ เลือกทั้งหมด (พร้อมปุ่มลัด แถวที่ทำไม่ได้เป็นสีจาง
  รหัสผ่านตัด/คัดลอกไม่ได้) โปรแกรมไม่ต้องเขียนอะไร; จะเพิ่มแถวของตัวเองใส่ `Program::text_menu(id, items)` (เบราว์เซอร์เพิ่ม
  "วางแล้วไป") แถวของ phai-app ขึ้นต้น `phai-text:` ทำเป็นปุ่มลัดของมันเอง แถวอื่นไปที่ `Program::menu` เหมือนเดิม;
  ถ้าโปรแกรมเปิดเมนูเองใน `Program::context` (คืน true) เมนูนี้ไม่ขึ้น
- **เลิกทำ / ทำซ้ำในช่องพิมพ์ทุกช่อง** (2026-12-11 จาก phai-browser): Ctrl+Z ถอยหนึ่งขั้น Ctrl+Y หรือ Ctrl+Shift+Z ไปข้างหน้า และแถว
  "เลิกทำ" "ทำซ้ำ" บนสุดของเมนูคลิกขวา (จางเมื่อไม่มีขั้น) ตัวอักษรที่พิมพ์ต่อกันเป็นขั้นเดียว จนเว้นวรรค หยุดเกิน 1 วินาที
  ย้ายเคอร์เซอร์ หรือแก้แบบอื่น; วาง ตัด Enter หรือพิมพ์ทับคำที่เลือก เป็นขั้นละครั้ง ประวัติอยู่ที่ `Live::edit_history`
  (`phai_surface::undo::History`) ช่องละไม่เกิน 100 ขั้นและ 4 MB ถ้าโปรแกรมเปลี่ยนคำในช่องเอง (`live.edits.insert`) ประวัติเก่าถูกทิ้ง
  จึงไม่มีการเลิกทำย้อนทับคำของโปรแกรม ช่อง `readonly` ไม่เก็บ โปรแกรมถูกบอก `Program::typed` ทุกครั้งที่คำเปลี่ยน;
  ทำเองได้ด้วย `phai_ui::drawn::undo_redo(live, id, back)` ยังไม่มี: ช่องพิมพ์ในกล่องโต้ตอบ (dialog) ซึ่งเก็บ Edit ของตัวเอง
- **ปุ่มบน taskbar, การแจ้งเตือน, jump list** (phai-app `taskbar.rs` 2026-12-10):
  - `phai_app::set_progress(Progress::{None, Unknown, Part(f), Failed})` แถบความคืบหน้าบนปุ่ม taskbar (ITaskbarList3) เรียกบ่อยแค่ไหนก็ได้
    Windows ถูกบอกเฉพาะเมื่อเปลี่ยน
  - `phai_app::notify(tip, title, words)` การแจ้งเตือนของ Windows (ไอคอนใน tray ที่ Windows 10/11 แสดงเป็นการแจ้งเตือน หายไปเมื่อปิดหน้าต่าง)
    คลิกแล้วหน้าต่างขึ้นหน้าและ `Program::notification_clicked()`; `phai_app::in_front()` หน้าต่างอยู่หน้าสุดไหม
  - `phai_app::taskbar::set_jump_list(&[Task { words, args, icon }])` งานในเมนูคลิกขวาของปุ่ม taskbar และ Start (ว่าง = เอาออก)
- **จอสัมผัส** (phai-app `touch.rs` 2026-12-10, Windows WM_POINTER; ใช้กับ wl_touch ของ Phai Desktop ได้): โปรแกรมไม่ต้องเขียนอะไร
  แตะ = คลิก, ลากนิ้ว = เลื่อน (ปล่อยขณะเลื่อนแล้วไหลต่อ), กดค้าง 0.6 วิ = คลิกขวา, สองนิ้วถ่าง/หุบ = ซูม (เหมือน Ctrl+ล้อ: `mods()` บอก Ctrl ระหว่างนั้น)
  ปากกาและเมาส์ไปทาง Windows เป็นเมาส์ตามเดิม
- **ทุก event ของระบบ: `phai-os/crates/phai-app/docs/events.md`** ตารางทุกอย่างที่ Windows และ Wayland ให้ อันไหนทำแล้ว (และโปรแกรมเห็นเป็นชื่ออะไร) อันไหนยัง
  ทำแล้วเพิ่ม 2026-12-10: Windows ปิดเครื่อง/ออกจากระบบ โปรแกรมได้ `closing` ก่อนถูกปิด (บันทึกงานทัน), ได้ focus คืนแล้ววาดใหม่, หน้าต่างที่ค้างนอกจอกลับมา, IME เปิดที่ช่องพิมพ์
- **control ที่ใช้ได้** (`draw` แล้วโปรแกรมวาดของตัวเอง แล้ว `draw_over` สำหรับป้าย `float` และเมนู): `label`, `button`, `panel`, `group`, `picture`, `progress`, `edit`, `textarea`, `tabs`, `list` (`listbox`), `combo`, `checkbox`, `slider` ชนิดอื่นในฟอร์ม Phai
  ถูกตรวจว่าผิดตอนเปิดหรือบันทึก (ยังวาดไม่ได้ ไม่ปล่อยหายเงียบๆ)
- **Look 2** (เพิ่ม 2026-12-06 สำหรับแผงควบคุมแบบใหม่ของ Phai Desktop; เจ้านาย: "ทำให้มันล้ำๆ หน่อยสิ", "รับ แก้ Studio
  เองเลย"; phai-os `desktop/docs/look2.md`; ตัววาดอยู่ใน `crates/phai-surface/src/modern.rs`):
  - `checkbox` class `switch` = สวิตช์เปิด/ปิด (ไม่มี class = ช่องติ๊กพร้อมคำ) สถานะใน `Live::checked`
    คลิก: `FORM.click_check(area, &mut live, x, y)` สลับให้แล้วคืน control (เรียกเมธอดของมัน)
  - `slider` = แถบเลื่อน ค่า 0..1 ใน `Live::value` มีไอคอน `image` ทางซ้ายได้ กด/ลาก:
    `FORM.slide(area, &mut live, x, y, held)` (`held` = id ของแถบที่กำลังลาก เมาส์ออกนอกแถบก็ยังเลื่อนต่อ)
  - `combo` class `segmented` = ตัวเลือกเรียงในแคปซูลเดียว คลิกที่ไหนเลือกตัวนั้นทันที (ไม่มีรายการเปิดลงมา)
    ผ่าน `FORM.click_combo` เหมือน combo ปกติ (`ComboClick::Chose`)
  - `panel` class `group` = การ์ดกลุ่มมนของแถวตั้งค่า; `label` class `section` = หัวข้อกลุ่มเล็กจาง
  - `picture` class `tile tile-<สี>` = ไอคอนขาวบนสี่เหลี่ยมมนสี (`gray slate blue violet green orange pink teal red indigo`)
  - `button` class `nav tile tile-<สี>` = แถวของรายการหน้าที่ไอคอนอยู่บนสี่เหลี่ยมสี (แถบข้างของหน้าตั้งค่า)
  - `button` class `link tile tile-<สี>` (2026-12-12, ตั้งค่าไผ่จัดหมวด) = แถวที่พาไปอีกหน้า แบบแถวของ Windows Settings:
    ไอคอนบนแผ่นสี, บรรทัดแรกของคำเป็นชื่อ, บรรทัดที่สอง (`\n`) จางอยู่ใต้, › ชิดขวา, ชี้แล้วทั้งแถวสว่าง
    ทั้งแถวเป็นปุ่มเดียว (`hit`) ไม่ต้องวางป้ายทับ; โปรแกรมเปลี่ยนบรรทัดล่างด้วย `live.set_text(id, "ชื่อ\nค่าตอนนี้")`
    ตัวอย่าง: หน้าหมวดของ `phai-os/crates/phai-display/src/control_panel.phf` (`go_*`)
  - แถว `nav` ที่ซ่อน (`live.hidden`) ไม่ทิ้งช่องว่าง: แถว `nav` ที่อยู่ใต้มันในรายการเดียวกัน (x เดียวกัน) เลื่อนขึ้นมาแทน
    ส่วนอื่นของฟอร์มไม่ขยับ (2026-12-12: Phai Server ไม่มีหมวดบลูทูธและอุปกรณ์)
- **หน้าตาเลือกด้วย `class`**:
  - `label`: `heading` (ใหญ่ หนา), `dim` (จาง), `emerald`, `right` / `center` (ชิดขวา / กลาง)
  - `button`: แคปซูลแก้ว ชี้แล้วพองเด้งแบบหยดน้ำ; `primary` มีแสงมรกต; มี `image` = ไอคอนหน้าคำ;
    `nav` = แถวของรายการหน้า (ไอคอน `image`) มีแถบเลือก (pill) ไหลเด้งไปหาแถวที่เลือก;
    `flat` = ปุ่มแบน ปกติเห็นแค่ไอคอนและคำ เอาเมาส์ไปชี้แล้วค่อยขึ้นแสงนุ่มกับขอบ (แบบปุ่มบนแถบเครื่องมือของเบราว์เซอร์)
    `choice` = ปุ่มหนึ่งในกลุ่มตัวเลือก (เช่นขนาดจอ) ปุ่มที่เลือกอยู่สว่างแบบ `primary` โปรแกรมเลือกด้วย
    `live.check_choice(&["s1", "s2", "s3"], "s2")` ไม่ต้องใส่ "•" หน้าคำเอง (phai-os ข้อ 9, 2026-12-06)
    `owner` = ปุ่มที่จะถามรหัสของเจ้าของเครื่องก่อนทำ (แบบโล่บนปุ่มของ Windows; เจ้านาย 2026-12-15): มีโล่เส้นเล็กสี accent
    ชิดขวาในปุ่ม (ไม่มีไอคอน: ต่อท้ายคำ) ใส่คู่กับ class อื่นได้ (`primary owner`)
  - **ไม่มีตัวหนา** (เจ้านาย 2026-12-05: "font ก้ไม่ต้องเอา bold ด้วย"): คำบนปุ่ม แถว `nav` ที่เลือก แถวที่เลือกของ `list`
    และหัวของ dialog เป็นตัวธรรมดา ที่เลือกอยู่ดูจากแสงและสีคำ ตัวหนามีแค่ `label` class `heading` และ control ที่ฟอร์มใส่ `bold = true`
  - `panel`: `card` (การ์ดแก้ว), `line` (เส้นแบ่ง), `bar` (แถบใต้แถวแท็บ สีเดียวกับแท็บที่เลือก), `frame` (สีพื้นหลังแท็บ
    สำหรับมุมขวาบนที่ phai-app วาดปุ่มย่อ/ขยาย/ปิดเมื่อหน้าต่างไม่มี title bar: `Program::frameless`), ไม่มี class =
    พื้นที่ที่โปรแกรมวาดเอง (`FORM.rect(area, id)`)
  - `picture`: ไอคอนของไผ่ชื่อ `image`; `progress`: หลอดแก้วน้ำมรกต ค่าจาก `Live::value`
  - `tabs` (2026-12-04, สำหรับ Phai Browser): แถบแท็บแบบเว็บเบราว์เซอร์ แต่ละแท็บมีไอคอน (`image`) ชื่อ และ × ปิด
    แท็บที่เลือกเป็นสีเดียวกับแถบเครื่องมือข้างล่าง มุมบนมน เชิงแท็บโค้งออกไปหาแถบ (panel class `bar`) จึงดูเป็นชิ้นเดียว
    แท็บอื่นมีเส้นบางคั่น ชี้แล้วสว่าง มี + ต่อท้ายแท็บสุดท้าย ชื่อแท็บและแท็บที่เลือกมาจากโปรแกรม (`Live::tabs`)
    คลิก: `FORM.tab_hit(area, &live, x, y, middle)` ได้ `TabHit::Show(i)`, `Close(i)` (× หรือปุ่มกลาง), `New`;
    phai-app ส่งให้ `Program::tab(id, hit)` (ตัวอย่าง: `phai-browser/crates/phai-browser/src/browser.phf`)
  - `panel` class `chips` = แถวปุ่มเล็กที่โปรแกรมใส่เอง (แถบที่คั่นหน้า ไฟล์ล่าสุด) ชิปจาก `Live::chips`
    (`phai_surface::Chip { id, words, picture, icon, holds }`) ไม่พอที่ก็ตัดทางขวาเหมือน Chrome
    คลิก (ปล่อยที่เดิม) → `Program::chip(id, i, false)`; ปุ่มกลาง → `chip(id, i, true)` ทันที
    **ลากได้ (2026-12-11, จาก phai-browser):** กดค้างแล้วลากเกิน 4 px ตามแถว เส้นสีเน้นบอกที่จะไปวาง ชิปที่ `holds = true`
    (โฟลเดอร์) ลากไปกลางชิปจะสว่างพร้อมขีดใต้ = ใส่เข้าไป ตัวที่ลากตามตัวชี้แบบโปร่งนิดๆ; ปล่อยแล้วได้
    `Program::chip_moved(id, from, ChipDrop::Before(i) | ChipDrop::Into(i))` เฉพาะที่เปลี่ยนจริง (วางที่เดิม นอกแถว
    หรือแถวถูกซ่อนระหว่างลาก ไม่บอก) สถานะอยู่ใน `Live::chip_drag`; ทดสอบด้วย `phai_ui::drawn::drag(prog, from, to, steps, hold)`
  - เพิ่ม 2026-12-04 สำหรับ Phai Browser (เจ้านาย: "compact ... clean", "ดูตัวอย่าง chrome เป็นหลัก"):
    `edit` class `address` = ช่องที่อยู่แบบเบราว์เซอร์ คลิกครั้งแรกเลือกข้อความทั้งหมด (พิมพ์ทับได้ทันที Ctrl+A ก็เลือกทั้งหมด)
    ไม่มีกรอบของตัวเอง; `panel` class `field` = ยาเม็ดสีเทาข้างหลังช่องนั้นและปุ่มข้างๆ (☆) ขึ้นขอบสีเน้นเมื่อช่องมีเคอร์เซอร์;
    `label` class `float` = ป้ายเล็กลอยเหนือสิ่งที่โปรแกรมวาด (สถานะมุมล่างซ้ายของหน้าเว็บ) แสดงเฉพาะเมื่อมีคำ
    `label` class `wrap` = คำหลายบรรทัดเท่าที่ความสูงของป้ายรับได้ ตัดระหว่างคำ (คำไทยด้วย) บรรทัดสุดท้ายจบด้วย … เมื่อยังเหลือ;
    ป้ายสูงบรรทัดเดียวยังเป็นบรรทัดเดียว (phai-os ใบรับรองไผ่, 2026-12-14)
    ปุ่ม `flat` และชื่อแท็บไม่เป็นตัวหนา ("toolbar ไม่เอา bold")
- **เพิ่ม 2026-12-05 ตามที่ phai-os และ phai-office ขอ** (docs/requests.md, ตัวอย่างครบทุกตัว: `crates/phai-surface/tests/office/office.phf`
  เทสต์ `crates/phai-surface/tests/office_form.rs`):
  - `list` (หรือ `listbox`) = รายการให้เลือก แต่ละแถวมีรูปจากโปรแกรมหรือไอคอนของไผ่ ชื่อ และบรรทัดรองสีจาง
    (`phai_surface::Row::new(id, ชื่อ).more(...).icon(...)` หรือ `.picture(w, h, rgba)`) โปรแกรมใส่แถวใน `live.lists`
    คลิก: `FORM.click_list(area, &mut live, x, y)` ได้แถวที่เลือก; ↑ ↓ Home End ผ่าน `FORM.type_key` เลื่อนให้เห็นแถวที่เลือกเอง
    ล้อเมาส์: `FORM.scroll(area, &mut live, x, y, notches)`; แถวที่เลือก: `live.chosen(id)`; ไม่มีแถว = แสดงคำของ control จางๆ
  - `List::roomy` (2026-12-10, ระยะห่างแถว แน่น ปกติ โปร่ง ของสารไผ่ แบบ Outlook): แถวโปร่ง มีที่เพิ่ม `ROOMY` (8 px) ทั้งบนและล่าง
    คำสองบรรทัด ช่องด้านขวา และเครื่องหมายเลื่อนลงตาม; list ที่ compact ยังบางเหมือนเดิม
  - เมนู class `swatch tile-<สี>` (2026-12-10, เมนูหมวดของสารไผ่): สี่เหลี่ยมเล็กสีนั้นแทนไอคอน ไม่ต้องมีไอคอน จางเมื่อแถว off (`a_swatch_row_shows_its_colour`)
  - `Row::tags([(คำ, สี)])` (2026-12-10, หมวดของเมลในสารไผ่ แบบ Outlook): ป้ายมนสีเล็กๆ ซ้ายของ marks (แถวสองบรรทัดอยู่บรรทัดที่สอง)
    สีเป็นชื่อสีของ `modern::TILES` (`red` `orange` `yellow` `green` `blue` `violet`...; ชื่อที่ไม่รู้จักเป็นสีเริ่มของ tile) คำดำบนสีอ่อน (เหลือง)
    คำขาวบนสีอื่น ป้ายกินที่ไม่เกินครึ่งของบรรทัดที่เหลือ ที่ไม่พอรวมเป็นป้ายเทา `+N` คำของแถวหลบให้ (`a_row_s_tags_are_pills_left_of_its_marks`)
  - `Row::tools([...])` (2026-12-10, ปุ่มลอยในแถวของสารไผ่ แบบ Outlook): ไอคอนสีของปุ่มเล็กที่ขวาของแถวเมื่อตัวชี้อยู่บนแถว (`List::hover`)
    แทนช่องด้านขวา แถวนั้นสว่างจางๆ กดแล้วเป็น `ListHit::Tool(row, k)` ส่งให้โปรแกรม (`list_part`) โดยไม่เลือกแถว ไม่เกิน `MOST_TOOLS` (5);
    `Form::hover_list(area, live, x, y)` เก็บแถวใต้ตัวชี้ (หัวกลุ่มไม่นับ เมนูหรือกล่องโต้ตอบเปิดอยู่ หรือออกนอกหน้าต่าง = ไม่มี) phai-app เรียกเองตอนเลื่อนเมาส์
  - `Row::face(name)` (2026-12-10, รูปผู้ส่งของสารไผ่ แบบ Outlook): วงกลมสีกับอักษรแรกของชื่อแทนไอคอนของแถว (อักษรตัวแรกเปล่าๆ ไม่มีสระบนล่างและวรรณยุกต์: ฝ ของ ฝ่ายบุคคล;
    ข้ามเครื่องหมายคำพูด วงเล็บ และสระหน้า เ แ โ ใ ไ อักษรละตินเป็นตัวใหญ่ ไม่มีอักษรเป็น ?) สีตามชื่อ `face_colour` (ชื่อเดียวกันสีเดียวกันเสมอ จาก `FACE_COLOURS` 8 สี);
    รูป (`picture`) มาก่อนหน้า หน้ามาก่อนไอคอน
  - `List::more_lines` (2026-12-10, ตัวอย่างข้อความ 1 2 3 บรรทัดของสารไผ่ แบบ Outlook): คำบรรทัดรองของแถวตัดเป็นหลายบรรทัด
    ตามคำ (ไทยด้วย breaks ของ painter) บรรทัดสุดท้ายตัดด้วย … คำที่ค้นเจอสว่างทุกบรรทัด แถวสูงขึ้นบรรทัดละ `MORE_LINE` (17 px);
    0 หรือ 1 คือบรรทัดเดียวเหมือนเดิม เกิน 3 คือ 3; ตัดคำแค่ 4,000 ไบต์แรก (หัวกลุ่มยังสูงเท่าแถว)
  - `list` class `compact` (phai-os ข้อ 10, 2026-12-06, แบบหน้า Installed apps ของ Windows) = แถวบาง (44 px มีบรรทัดรอง,
    32 px ไม่มี) รูปและไอคอน 24 px; ทุก list ใส่ช่องด้านขวาของแถวได้ `Row::cells(["0.2.23", "120 MB"])` (คอลัมน์กว้างเท่าคำที่ยาวสุด
    คำชิดขวา สีจาง) และเมนูของแถว `Row::menu(["เปลี่ยนชื่อ", "ถอนโปรแกรม"])` ซึ่งมีปุ่ม "…" ท้ายแถว คลิกที่ "…" ผ่าน
    `FORM.click_list` เดิม: เลือกแถวนั้นและเปิด `live.menu` ใต้ "…" รายการที่คลิกมาที่ `Program::menu(id)` เหมือนเมนูอื่น
    โปรแกรมอ่านด้วย `live.row_choice(id)` ได้ (id ของ list, id ของแถว, คำที่เลือก) หรือ None ถ้าเป็นเมนูอื่น
  - `list` class `desktop` (2026-12-09, ไอคอนบนเดสก์ท็อปของ phai-display) ในมุมมอง `View::Icons(px)`: ไอคอนบนวอลเปเปอร์เอง
    ไม่มีแถบหลังตัวที่เลือก ไม่มีกรอบ ไอคอนสีของแถว (`Painter::app_icon_lit`: เงานุ่ม หรือเรืองแสงใต้เมาส์) ตัวใต้เมาส์พองขึ้น
    ถึง 18 % และลอยขึ้น 6 ตามสปริง `<list>#row<i>` (`FORM.hover_keys`), ชื่อใต้ไอคอนสองบรรทัดอย่างมาก มีเงาเข้มให้อ่านได้บนรูปใดก็ได้;
    `FORM.desktop_hit(area, live, x, y)` ได้แถวที่ชี้ (ระหว่างไอคอน: ไม่มี); มุมมองอื่นวาดเป็น list ธรรมดา
    ตัวอย่าง: `phai-os/crates/phai-display/src/desktop.phf` list `icons` และ `desktop.rs` (`icons`, `icon_at`, `icon_place`)
  - `edit` class `password` มีลูกตาทางขวาของช่อง (เพิ่ม 2026-12-05 เจ้านาย: "ช่อง password ให้มีลูกตาเปิดดูได้ด้วย
    เผื่อคนคีย์กดแป้นผิด") คลิกที่ลูกตาแล้วเห็นตัวอักษรที่พิมพ์ คลิกอีกครั้งเป็นจุด (`live.shown`, `FORM.click_text` จัดการเอง;
    ไอคอน `eye-16` / `eye-off-16` ของไผ่) แสดงอยู่ก็ยังไม่ให้คัดลอกออก (`copy_words`); กรอบของช่องคลุมทั้งที่ของมัน
    ลูกตาอยู่ในกรอบ (2026-12-09 ตามช่องรหัสผ่านเดิมของ phai-display; ก่อนหน้านั้นกรอบสั้นกว่า ลูกตาอยู่นอกกรอบ)
  - ภาษาที่กำลังพิมพ์ในช่อง (2026-12-09, หน้าเข้าสู่ระบบของ phai-display ไม่มีแถบเมนูบอก และรหัสผ่านเป็นจุด):
    `live.typing = Some("lang-th".into())` (หรือ `"lang-en"`) = ไอคอน `lang-th-16` ทางขวาในช่องบรรทัดเดียวที่มีคีย์บอร์ด
    (ซ้ายของลูกตาในช่องรหัสผ่าน) คำในช่องหยุดก่อนถึงมัน; `None` = ไม่แสดง (เหมือนเดิม)
  - ที่ว่างท้ายช่องบรรทัดเดียว (2026-12-12, เบราว์เซอร์ไผ่: ปุ่มติดตั้งแอป / "เปิดในแอป" ท้ายช่องที่อยู่ แบบ Chrome):
    `live.end_room.insert("address".into(), 40)` = เว้นทางขวาของช่อง 40 px ให้ปุ่มที่ฟอร์มวางทับไว้ คำ เคอร์เซอร์ และการคลิกของช่อง
    หยุดก่อนถึงมัน (คลิกตรงนั้นไปถึงปุ่ม ไม่ใช่ช่อง: `text_box`) มากเกินช่อง = ช่องกว้าง 0; ไม่มี/0 = ทั้งช่อง
  - มุมของช่องพิมพ์จาก CSS: `edit { border-radius: 10px; }` (ไม่บอก = 8 ของ Look 2)
  - กรอบหน้าต่างของ Phai OS (2026-12-09, ยกจาก `shell::draw` ของ phai-display: ทุกหน้าต่างของ Phai Desktop เป็นหน้าต่างของฟอร์ม
    กรอบจึงเป็นของ Studio) `phai_surface::window::draw(p, frame, title_h, &Frame { title, active, hovered, lights, opaque }, css)`
    เงา แก้วฝ้า (ทั้งกรอบ หรือแถบชื่ออย่างเดียวเมื่อโปรแกรมทึบ: `Painter::frost_in`) ขอบ ชื่อกลาง ไฟสามดวงทางขวา (`window::light(frame, k)`
    ใช้หาที่กด) แล้ว `window::draw_over` วงแสงของหน้าต่างที่อยู่หน้าสุด; หน้าตาจาก CSS ชนิด `window`: `border-radius` `border-color`
    `color` (ชื่อ) และ `window:focus` (`color`, `accent-color` = วงแสง); painter ใหม่สองตัว `frost_in`, `shadow_soft` (มีค่าเริ่มต้นให้)
  - `label` หนาได้จาก CSS ด้วย (2026-12-09, ตัวติดตั้งของ phai-display): `font-weight: 700` (600 ขึ้นไป) ในสถานะใดก็ได้
    เช่น `label.dim:checked { color: #f0fff8; font-weight: 700; }` แล้วโปรแกรมใส่ `live.checked` ให้ป้ายของแถวที่กำลังพิมพ์
  - `checkbox` (ไม่ใช่ switch) วาดเครื่องหมายถูกด้วยเส้นเอง ไม่ใช้ไอคอน (2026-12-09: ไอคอน `ok` ของไผ่เป็นวงกลมมีถูก
    ใหญ่กว่ากล่อง) ขาวบนกล่องสีเข้ม เข้มบนกล่องสีอ่อน (`accent-color` เหลืองของคำเตือน)
  - `combo` class `segmented` ที่โปรแกรมเลือกให้ ต้องมีรายการก่อน: `live.set_items(id, ...)` แล้ว `live.choose(id, Some(i))`
    (`choose` ทิ้งที่เลือกเมื่อยังไม่มีรายการ) รายการในภาษาของฟอร์มได้จาก `live.designed(c)` แยกบรรทัด
  - `combo` (เพิ่ม 2026-12-05 ตามที่ phai-os ขอ ข้อ 11; เจ้านาย: "ใส่ไปให้หมด ใน display ทำเป็น combobox") = กล่องของธีม
    (`Theme::field_box`: ธีมแก้วมรกตเป็นแคปซูลแก้ว ธีมสว่างและมืดเป็นช่องเหมือนช่องพิมพ์ข้างๆ สีจาก `background` `border-color`
    `color` ของ sheet kind `combo` คำอ่านออกเสมอ: `Theme::readable`; 2026-12-09 ใบไผ่พบว่าแก้วเขียวเข้มบนธีมสว่างอ่านไม่ออก)
    แสดงรายการที่เลือกกับลูกศร คลิกแล้วรายการเปิดลงมาบนกระดาษเมนูของธีม (แก้วในธีมแก้ว) (ไม่มีที่ข้างล่างก็เปิดขึ้น) ทับ control อื่นทั้งหมด (`draw_over`)
    แสดงได้ 8 รายการ ที่เหลือเลื่อนด้วยล้อ (`FORM.scroll`); รายการจาก `items = [...]` ในฟอร์ม (Studio เขียนลงคำของ control
    บรรทัดละรายการ) หรือจากโปรแกรม `live.set_items(id, vec)`; `live.choose(id, Some(i))`, `live.chosen_index(id)`
    คลิก: เรียก `FORM.click_combo(area, &mut live, x, y)` **ก่อน** `hit` ทุกครั้ง (รายการที่เปิดอยู่ทับปุ่มข้างใต้) ได้
    `ComboClick::Opened`, `Closed` (คลิกที่อื่นปิดรายการและใช้คลิกนั้นไป) หรือ `Chose(c, i, เปลี่ยนไหม)` แล้วเรียก
    `clicked(events, c)` เมื่อเปลี่ยน (`on_change = "..."` ในฟอร์มคือเมธอดนี้); แป้นพิมพ์: `FORM.combo_key(&mut live, k)`
    ปิดอยู่ ↑ ↓ Home End เปลี่ยนที่เลือกทันทีแบบ combo ของ Windows, เปิดอยู่เลื่อนแถวที่สว่าง Enter เลือก; Esc: `live.close_combos()`
  - `panel` class `document` = หน้าเอกสาร (สำหรับโปรแกรมพิมพ์เอกสาร) หน้า A4 เรียงลงบนพื้นเทา มีเงา เลื่อนและซูมได้
    (`phai_surface::Doc` ใน `live.docs`: `Doc::a4(หน้า)`, `zoom`, `scroll_by`, `zoom_to`) โปรแกรมวาดแต่ละหน้าเป็นรูป
    (`doc.pictures.insert(หน้า, Picture)`) control ตัดให้พอดีที่ของมันเอง ตำแหน่งบนหน้าเป็นพิกเซลของหน้าที่ 100 %
    (96 ต่อนิ้ว) คลิก: `FORM.click_doc` ได้หน้าและตำแหน่งบนหน้า (ลากเลยขอบได้ตำแหน่งใกล้สุด `Doc::nearest`)
    โปรแกรมบอก caret (`doc.caret`) และส่วนที่เลือก (`doc.chosen`) control วาด caret กะพริบเหนือหน้า (`show_caret` เลื่อนให้เห็น)
    แป้นพิมพ์ทุกตัวเป็นของโปรแกรม (`type_key` คืน false) ตัวอักษรไทย Kedmanee มาจาก phai-app เป็น `Key::Char`
    class `document typing` = เอกสารที่พิมพ์ลงได้: Tab เป็นของโปรแกรมด้วย (พิมพ์แท็บแบบโปรแกรมเอกสาร ไม่ย้ายไป control ถัดไป;
    `Form::tab` คืน false) ไม่มี `typing` = Tab ผ่านเอกสารไปตามลำดับ (2026-12-07, phai-office ใบไผ่ `apps/phai-bai/src/bai.phf`)
    **คอลัมน์มาร์กอัป** (แบบ Word: ข้อคิดเห็นและการแก้ไขที่ติดตามอยู่ขวาของหน้า; 2026-12-08 session ของ phai-office สำหรับใบไผ่):
    `doc.markup = 300` (พิกเซลของหน้าที่ 100 %, 0 = ไม่มี) หน้าขยับซ้ายให้หน้ากับคอลัมน์อยู่กลางด้วยกัน คอลัมน์เป็นเทาอ่อน
    ติดขวาหน้า มีเงาร่วมกับหน้า `doc.markup_rect(r, หน้า)` = ที่ของคอลัมน์บนจอ (โปรแกรมวาดการ์ดเองในนั้น) คลิกในคอลัมน์
    ได้ `DocPoint` ที่ x เกินความกว้างหน้า (`Doc::at`, `Doc::nearest`) ลากเลยคอลัมน์ไม่เกินขอบมัน เมาส์ในคอลัมน์เป็นลูกศร
    ไม่ใช่ I-beam; หน้าที่เห็นหาด้วยเลขคณิต (เอกสารหลายพันหน้า) ตัวอย่าง `phai-office/apps/phai-bai/src/bai/comments.rs`
  - รูปจากโปรแกรมลง `panel` หรือ `picture`: `live.set_image(id, w, h, rgba)` (ใหญ่สุดที่พอดี คงสัดส่วน อยู่กลาง), `clear_image`
  - `textarea` class `readonly` (2026-12-09, บานอ่านของสารไผ่) = อ่าน เลือกด้วยแป้น และคัดลอกได้ แต่พิมพ์ ลบ วาง ตัด ไม่เปลี่ยนคำ
  - `textarea` เลื่อนด้วยล้อเมาส์ (2026-12-10, สารไผ่): `Form::scroll_text` ครั้งละ 3 บรรทัด ไม่เลยหน้าแรกหรือหน้าสุดท้าย เคอร์เซอร์อยู่ที่เดิม
    (`Edit::scrolled` จนกว่าแป้นหรือการคลิกจะย้ายเคอร์เซอร์) phai-app ส่งล้อมาให้เอง (`wheel_with` วัดด้วยฟอนต์จริง);
    `Form::page_text(p, area, live, id, down)` เลื่อนทีละหน้า (บรรทัดที่เห็นลบหนึ่ง) คืน false เมื่อสุดทางแล้ว (อ่านด้วยแป้นเดียวของ Outlook);
    `edit::view_top` คือบรรทัดแรกที่วาด ใช้ร่วมกันทั้งวาด คลิก และแป้น การคลิกหลังเลื่อนจึงลงบรรทัดที่เห็น
    (`Form::type_key` ไม่รับ Char Enter Backspace Delete ของช่องนี้) โปรแกรมใส่คำด้วย `live.edits`; วาดไม่มีกล่องของตัวเอง (บานอ่านเป็นกระดาษ ไม่ใช่ช่องกรอก)
  - **ซูมคำของช่อง** `edit`/`textarea` (2026-12-10, ซูมบานอ่านของสารไผ่): `live.zoom.insert(id, เปอร์เซ็นต์)` คำใหญ่หรือเล็กลง
    บรรทัด เคอร์เซอร์ และที่คลิกตามไปด้วย; 100 หรือไม่ใส่ = ตามที่ออกแบบ; เก็บไว้ 10 ถึง 500 (`ZOOM_LEAST`, `ZOOM_MOST`);
    `zoomed_font(c, live)` บอกขนาดที่วาดจริง (เทสต์ `a_text_box_s_words_zoom`); Ctrl+ล้อเมาส์บนช่องที่โปรแกรมใส่ไว้ใน `live.zoom` ซูมทีละ 10 เปอร์เซ็นต์ (`Form::zoom_text`, phai-app ส่งต่อแล้วบอกโปรแกรมด้วย `Pointer::Wheel`) ช่องที่ไม่ได้ใส่ไว้ไม่ซูม
  - class `fold` ทุกชนิด (2026-12-09, แถว สำเนาลับ จาก และไฟล์แนบ ในหน้าต่างเขียนเมลของสารไผ่): เมื่อโปรแกรมซ่อน (`live.hidden`)
    แถวของมันพับเก็บ: ตั้งแต่ขอบบนของมันถึงขอบบนของ control ถัดไปข้างล่าง control ที่ยึดขอบบนและอยู่ข้างล่างเลื่อนขึ้น
    ตัวที่ยึดทั้งบนและล่าง (เนื้อเมล) สูงขึ้นแทน ป้ายกับช่องในแถวเดียวกันเป็น `fold` ทั้งคู่ พับครั้งเดียว (`Form::layout_live`;
    เทสต์ `a_hidden_fold_gives_its_rows_back`)
  - แถวของ `list` มีไอคอนสีได้ (2026-12-09, รายการเมลของสารไผ่): `Row::colour_icon("flag")` ใช้ไอคอนสีชุดเดียวกับ ribbon (`ribbon::icon_names`) วาดเป็นสีของมันเอง ทั้งแถว แถว compact และมุมมองอื่น; `Row::icon` ยังเป็นไอคอนของไผ่ตามเดิม
  - panel class `treemap` (2026-12-09, session ของ phai-rak สำหรับรากไผ่; เจ้านาย: "เพิ่มเมนูที่ขาด"): ส่วนของทั้งหมดเป็นกระเบื้อง
    แต่ละแผ่นใหญ่ตามส่วนของมัน วางแบบ squarified (Bruls, Huizing, van Wijk 2000) โปรแกรมใส่ `live.treemaps[id] = treemap::Map { tiles, chosen }`
    `Tile::new(id, คำ, ค่า).more("80 GB").tiles(ลูก)`: แผ่นที่มีลูกและใหญ่พอ (กว้าง 60 สูง 48 ขึ้นไป) มีแถบชื่อแล้ววางลูกข้างใน (ลึกสุด 3 ชั้น)
    ชั้นละไม่เกิน 300 แผ่น ที่เหลือรวมเป็น "อื่นๆ N รายการ" (ไม่มี id), ค่า 0 ไม่วาด, ไม่มีอะไรเลยบอก "ไม่มีอะไรให้แสดง";
    `treemap::hit(r, map, x, y)` ให้ id ของแผ่นลึกสุดที่ตรงนั้น (โปรแกรมรับคลิกเองใน `Program::pointer`), `chosen` มีขอบสี accent;
    สีอ่อนบนธีมสว่าง เข้มบนธีมมืด ลูกเป็นเฉดของแม่; เทสต์ `treemap::tests::*`
  - ต้นไม้และช่องติ๊กในมุมมอง `View::Details` (2026-12-09, session ของ phai-rak สำหรับรากไผ่; เจ้านาย: "mark folder ที่จะลบได้
    และมีช่องให้ติ๊กว่า จะลบไหม"): `Row::depth(n)` เยื้องคำ 16 ต่อชั้น, `Row::fold(open)` มี ▸ / ▾ หน้ารูป คลิกได้
    `ListHit::Fold(i)` (แถวถูกเลือกด้วย), `Row::check(ticked)` ช่องติ๊กอยู่ถัดจาก ▸ / ▾ หน้ารูปของแถว เยื้องตามต้นไม้ (เจ้านาย: "เอาปุ่มติ๊ก ไปไว้ถัดจาก folder"; แถวที่ไม่มีช่องเว้นที่ไว้ รูปจึงตรงกัน: `list::tree_parts`)
    คลิกได้ `ListHit::Check(i)` (ที่เลือกไม่เปลี่ยน) ทั้งสองมาที่ `Program::list_part` โปรแกรมเปิด/ปิด ติ๊ก/เลิกติ๊กเอง แล้วใส่แถวใหม่;
    `Column::units()` = ช่องเป็นขนาด ลงสีตามหน่วย ไม่หนา (เจ้านาย: "แสดงเป็น gb, mb, kb" ใส่สีตามหน่วย, "ไม่ต้อง bold"): TB/GB สีคำของธีม, MB กึ่งกลางระหว่างสีคำกับสีจาง, KB/ไบต์ สีจาง (`list::unit_ink`);
    คอลัมน์ที่เป็นทั้ง `meter()` และ `units()` แถบมีสีตามหน่วย (เจ้านาย: "แสดงสี เป็น graphics ด้วย"): TB/GB ส้มแดง MB อำพัน KB สี accent (`list::unit_hue`);
    `font_size` ของ list (pt) = ขนาดคำในมุมมอง Details (`List::font` px, ช่อง 0.5 เล็กกว่า, หัวคอลัมน์ไม่เกิน 12; ไม่ใส่ = 13): โปรแกรมตั้ง `List::font` ให้ตรงกับฟอร์มไว้ด้วย ไม่งั้นรายการถูกคัดลอกทุกครั้งที่วาด;
    `Column::check()` = คอลัมน์ของช่องติ๊ก (เจ้านาย: "ช่องติ๊ก เอาไปไว้หลัง column โฟลเดอร์"): ช่องอยู่กลางคอลัมน์นั้นแทนข้าง ▸ / ▾
    คลิกตรงไหนในช่องนั้นก็เป็น `ListHit::Check(i)`, ช่องของแถวในคอลัมน์นั้นให้เป็นคำว่าง; แถวที่ติ๊กแล้ว (`check: Some(true)`) มีสีส้มอ่อนรองหลังทั้งแถว
    (`list::ticked_wash`, เจ้านาย: "ถ้าติ๊กแล้ว ก็ให้สี rows นั้นเปลี่ยน") ใต้แสงของแถวที่เลือก;
    `Column::meter()` = คอลัมน์ที่วาด `Row::meter` เป็นแถบหลังคำของช่อง (ส่วนของโฟลเดอร์แม่) แถวที่ไม่มี meter ไม่มีแถบ;
    เยื้องลึกเกินคอลัมน์แรกหยุดก่อนคำจะไม่มีที่ (`list::fold_rect`, `list::tree_parts`; เทสต์ `a_tree_with_folds_and_a_meter_column`)
  - `edit` class `password` = วาดจุด • แทนแต่ละตัวอักษร (ตัวไทยกับสระวรรณยุกต์เป็นหนึ่งจุด) ตัวอักษรจริงอยู่ใน `live.edits` ตามเดิม
    คัดลอกออกไม่ได้: ให้ใช้ `FORM.copy_words(&live)` ซึ่งไม่ให้ของรหัสผ่าน
  - Tab: `FORM.tab(&mut live, back)` ย้ายไปช่องพิมพ์ รายการ หรือเอกสารถัดไปตามลำดับในฟอร์ม (back = Shift+Tab) วนกลับ
    ข้ามที่ซ่อน ช่องบรรทัดเดียวเลือกคำทั้งหมดให้พิมพ์ทับ
  - phai-app (ใน phai-os) ต้องต่อสายเรียกเหล่านี้: Tab, `click_list` และบอกโปรแกรมเมื่อแถวที่เลือกเปลี่ยน, `scroll`, `click_doc`,
    `copy_words` แทนการอ่าน selection เอง
- **ตารางคำ: ฟอร์มหลายภาษา** (2026-12-09, เจ้านายรับข้อเสนอของ phai-os: "ภาษาอังกฤษ ต้องมีมาด้วยเลย เหมือนๆ กับ windows"):
  ฟอร์มเขียนเป็นภาษาแรก (ไทย) เหมือนเดิม ภาษาอื่นอยู่ในไฟล์ข้างฟอร์ม ภาษาละไฟล์ `<ฟอร์ม>.<ภาษา>.phs` (`topbar.en.phs`,
  `topbar.lo.phs`; รหัสภาษา 2-3 ตัวเล็ก แล้วอาจมี `-` กับ 2-4 ตัว เช่น `zh-Hant`) บรรทัดละ `กุญแจ = คำ` UTF-8, `#` เป็นหมายเหตุ,
  ในคำ `\n` ขึ้นบรรทัด `\t` แท็บ `\\` แบ็กสแลช `\s` ช่องว่างที่หัวหรือท้าย; กุญแจซ้ำ: ตัวแรกชนะ
  - กุญแจ: `form.Title` ชื่อฟอร์ม, `<id>.Text` คำของ control (รายการของ combo บรรทัดละรายการ), `menu.<เมนู>.<id>` แถวของเมนู
    (แถวไม่มี id: ตำแหน่ง `menu.main.2`) ดู `phai_form::strings::words_of`
  - `phai-studio --words en <ฟอร์ม|โฟลเดอร์>` เขียนตารางทั้งไฟล์ให้: ทุกกุญแจตามลำดับในฟอร์ม คำไทยเป็นหมายเหตุเหนือแต่ละบรรทัด
    คำที่แปลแล้วคงไว้ ที่ยังไม่แปลเว้นว่างให้คนเติม กุญแจที่ฟอร์มไม่มีแล้วย้ายไปท้ายไฟล์ แล้วเขียนโค้ดของฟอร์มใหม่
  - Studio สร้างตารางเข้า `_ui.rs` (เรียงตามกุญแจ หาแบบแบ่งครึ่ง โปรแกรมไม่ต้องอ่านไฟล์ตอนรัน): `LANGUAGES`, `WORDS_EN`...,
    `words(lang)`, `set_language(&mut live, "en")` (ทุกคำเปลี่ยนในการวาดครั้งต่อไป; ภาษาที่ไม่มี/ว่าง = ไทย), `title_in(table)`,
    `menu_<เมนู>_in(table)`, `menu_named_in(name, table)` (`menu_named(name, english)` กับ `menu_<เมนู>_for(english)` ยังอยู่)
  - ภาษาของทั้งโปรแกรม: `phai_surface::words::set_language("en")` ครั้งเดียว (phai-display อ่าน `language = en` ใน
    /etc/phai/desktop.conf) แล้วแต่ละฟอร์มตอนสร้าง `Live` ทำ `<ฟอร์ม>_ui::set_language(&mut live, &words::language())`;
    `live.english()` บอกว่าแสดงเป็นอังกฤษไหม, `live.language` ภาษาที่แสดงอยู่
  - หน้าต่าง (`[[dialog]]`) หน้า Backstage (`[[sheet]]`) และริบบอน ก็อยู่ในตารางด้วย (2026-12-15, session ของ phai-office
    สำหรับใบไผ่ภาษาอังกฤษ): `dialog.<หน้าต่าง>.Title` `.ok` `.cancel` `.page1` แต่ละส่วน `dialog.<หน้าต่าง>.<id>` กับ `.hint`
    `.auto` `.items` (บรรทัดละแถว จำนวนแถวต้องเท่าของฟอร์ม ไม่เท่า = ใช้ของฟอร์มทั้งรายการ `words::items`) ส่วนที่ไม่มี id
    ตามตำแหน่ง `dialog.<หน้าต่าง>.p1.r2.c1` (แทรกแถวแล้วกุญแจเลื่อน: check บอกเป็นกุญแจที่ฟอร์มไม่มีแล้ว); Backstage
    `sheet.<หน้า>.<id>` กับ `.hint` `.title` `.c1` `.c1.detail`; ริบบอนเป็นคำละคำสั่ง ไม่ใช่ทั้งข้อความ: `ribbon.tab1`
    `ribbon.tab1.g2` `ribbon.<คำสั่ง>` `ribbon.<คำสั่ง>.about` (`ribbon::words_keys`) ช่องของกล่อง (ชื่อฟอนต์) ไม่แปล
    ฟอร์มที่มีตาราง: `dialog_x()` และ `sheet_x()` อ่านคำตามภาษาของโปรแกรม (`words::language()`) ตอนเปิด; ฟอร์มที่ไม่มี
    โค้ดเหมือนเดิมทุกตัวอักษร ริบบอนอ่านผ่าน `Live::ribbon(c)` ที่เดียว (วาด คลิก ค้นคำสั่ง ใช้คำชุดเดียวกัน)
  - คำที่โปรแกรมเขียนเอง (ข้อความแจ้ง ข้อผิดพลาด): ตารางของโปรเจกต์ `<โปรเจกต์>.en.phs` ด้วย
    `phai_surface::words::set_program_words(Some(words::table_from(include_str!("../x.en.phs"))))` แล้ว `words::tr("กุญแจ", "คำไทย")`
  - หรือไม่ต้องตั้งกุญแจเอง (2026-12-15): `phai-studio --program-words en <crate>` หาข้อความไทยทุกข้อความในโค้ดของ crate
    (ไม่นับ test คอมเมนต์ `*_ui.rs`) เขียน `<crate>/<ชื่อ>.en.phs` กุญแจเป็นตัวไทยเอง `t.<hash>`; ข้อความ `format!` ที่มีค่า
    เป็นแบบ `f.<hash>.th = แบบไทย` กับ `f.<hash> = แบบอังกฤษ` ช่องตามชื่อ (`{n}`) หรือตามลำดับ (`{}`) ย้ายที่ได้; รันอีกครั้ง
    เก็บคำที่แปลแล้วไว้ คำที่โค้ดไม่มีแล้วไปท้ายไฟล์ จบด้วย 1 เมื่อยังมีที่ไม่ได้แปล. โปรแกรมเรียก
    `words::say_in(Some(table), s)` ตรงที่คำออกไปหน้าจอ (ข้อความแจ้ง เมนู หน้าต่างก่อนวาด): ได้คำอังกฤษ ค่าในช่องที่เป็นคำ
    ของตารางก็แปลด้วย ไม่มีในตาราง: ไทยตามเดิม (ใบไผ่: phai-office apps/phai-bai/src/bai/english.rs)
  - `text_en` / `label_en` ในฟอร์ม (2026-12-04, เจ้านาย: "มีเปลี่ยนภาษาไหม?") ยังอ่านได้ เป็นคำอังกฤษของกุญแจนั้นเมื่อ `.en.phs`
    ไม่มี (ตารางมาก่อน)
  - `phai-studio check`: ตารางที่ยังไม่แปล (นับต่อฟอร์ม) กุญแจที่ฟอร์มไม่มีแล้ว บรรทัดที่อ่านไม่ได้ และฟอร์มที่ยังไม่มีตารางในภาษา
    ที่ฟอร์มอื่นของ crate เดียวกันมีแล้ว; โค้ดของฟอร์มที่ตารางเปลี่ยนหลังเขียนก็ "ไม่ตรงกับที่ Studio เขียน" จนเขียนใหม่
  - Designer: View > ฟอร์มเป็นภาษาถัดไป วนตามตารางข้างฟอร์มแล้วกลับเป็นไทย (View > ฟอร์มเป็นภาษาของฟอร์มเอง) แถบสถานะบอก
    จำนวนที่ยังไม่แปล ช่อง (ปุ่ม ป้าย ติ๊ก บรรทัดเดียว) ที่คำแปลยาวเกินมีกรอบแดง
  - ยังไม่ทำ: ภาษาขวาไปซ้าย (รหัสภาษารองรับแล้ว), หน้าตารางคำแบบตาราง ไทย | English ใน Studio (ตอนนี้แก้ไฟล์ด้วยมือ),
    ย้ายกุญแจตามเมื่อเปลี่ยนชื่อ control (ตอนนี้ check บอกเป็นกุญแจที่ฟอร์มไม่มีแล้ว), ฟอร์ม Windows (ใช้ `t()` กับตารางไทยของโปรแกรม)
- **ธีม** (`phai_surface::Theme`, 2026-12-04): `Live::theme` = `Theme::LIGHT` (สว่าง) `DARK` (มืด) `PHAI` (มรกต แก้วหยดน้ำ
  เป็นค่าเดิมของทุกฟอร์ม) `Theme::named("light")` อ่านจากไฟล์ตั้งค่า; ทุก kind วาดตามสีของธีม
- **เมนู** (`[[menu]]` ของฟอร์ม Phai, 2026-12-04): รูปแบบเดียวกับเมนูของฟอร์ม Windows แต่ `glyph` เป็นชื่อไอคอนของไผ่
  รายการที่มี `items` เป็นแถวปุ่มเล็กด้านขวา (ซูม − 100% +) รายการ `disabled` ในนั้นเป็นคำเฉยๆ (โปรแกรมเปลี่ยนคำได้);
  โค้ดที่สร้าง: `pub fn menu_<label>() -> Vec<MenuItem>` โปรแกรมเปิดด้วย `live.menu = Some(Menu::new(menu_main(), ขวา, บน))`
  phai-app วาดเหนือทุกอย่าง ชี้แล้วสว่าง คลิกแถวส่งไป `Program::menu(id)` คลิกข้างนอกหรือ Escape ปิด
  (ตัวอย่าง: เมนู ⋮ ของ `phai-browser/crates/phai-browser/src/browser.phf`)
  **คำสั่งเดียวอยู่ได้หลายเมนู** (2026-12-10, session ของ phai-office สำหรับสารไผ่): `id` เดียวกันในเมนูบาร์และในเมนูคลิกขวา
  (ตอบกลับ ลบ ของ Outlook) คือคำสั่งเดียว เมธอดเดียว โค้ดที่สร้างจับคู่ครั้งเดียว; ซ้ำในเมนูเดียวกัน หรือซ้ำกับ id ของ control
  ที่ไม่ใช่ handler ยังขึ้น "two things are called" (`a_command_may_be_in_two_menus`; ตัวอย่าง: `mail_context` ของ
  `phai-office/apps/phai-san/src/san.phf` ที่โปรแกรมใส่เมนูข้างให้ ย้าย กฎ ค้นหาที่เกี่ยวข้อง ด้วย `MenuItem::sub`)
  **เมนูฟอนต์แบบ Word** (2026-12-07, session ของ phai-office สำหรับใบไผ่): `MenuItem::heading("ฟอนต์ของธีม")` หัวกลุ่ม
  (เล็ก จาง ตัวหนา คลิกไม่ได้ ปุ่มลูกศรข้ามไป) `.face("Sarabun")` วาดคำของแถวด้วยฟอนต์นั้น (`Painter::text_face`/`width_face`;
  painter ที่โหลดฟอนต์ไม่ได้วาดด้วยฟอนต์ของตัวเอง) `.sample("สวัสดี")` คำตัวอย่างจางๆ ชิดขวาด้วยฟอนต์เดียวกัน
  เมนูสูงกว่าหน้าต่าง (ฟอนต์หลายร้อย) ถูกตัดให้พอที่ที่มี (ใต้ปุ่มถึงขอบล่าง หรือทั้งหน้าต่าง) มีลูกศรเล็กบนล่าง และเลื่อนได้:
  ล้อเมาส์บนเมนู (`FORM.scroll`, phai-app ส่งมาแล้ว) ↑ ↓ Home End (`FORM.type_key`) แถวที่สว่างอยู่ในที่เห็นเสมอ;
  PageUp PageDown Enter มาถึงโปรแกรม (`Program::key`) โปรแกรมส่งต่อ `menu.key(area, MenuKey::Enter)` ได้ `MenuHit::Item(id)`;
  คลิกลูกศร `menu.press(...)` ชี้ค้างบนลูกศร `menu.rest(area, x, y, dt)` ทุกเฟรม; แสดงฟอนต์ที่ใช้อยู่ `menu.light(area, i)`
  วาดเฉพาะแถวที่เห็น ไม่เก็บอะไรต่อแถว รับได้หลายพันแถว
- **แถบเมนู** (2026-12-06, เหมือน Notepad: ไฟล์ แก้ไข มุมมอง): `kind = "panel"` `class = "menubar"` ข้อความบรรทัดละเมนู
  `file | ไฟล์` (ชื่อเมนูใน `[[menu]] label = "file"` แล้วคำที่แสดง) โค้ดที่สร้างมี `menu_named(name, english)` (`menu_named_in(name, live.words)` ภาษาใดก็ได้)
  โปรแกรมคืนมันจาก `Program::menu_named` ของ phai-app; คลิกชื่อเมนูเปิดใต้ชื่อ คลิกซ้ำปิด ชี้ชื่ออื่นตอนเปิดอยู่สลับไป
  ปุ่มลัดของแถว (`key = "Ctrl+S"`) กดได้ทั้งหน้าต่าง แถวที่เลือกไปที่ `Program::menu(id)` ปุ่มลัดวาดเป็นปุ่มคีย์เล็กๆ
  ตัวอย่าง: สมุดจด `phai-os/crates/phai-notes/src/notes.phf`
  **แถบบนสุดของเดสก์ท็อป** (phai-os ข้อ 6, 2026-12-06 ยกจาก `shell::menubar` ของ phai-display): คำที่ขึ้นต้นด้วย `@` คือไอคอน
  (`start | @mark ไผ่`, `sound | @sound-16 40%`, บรรทัด `@lang-th` อย่างเดียวเป็นไอคอนเปล่าชื่อ `lang-th`) บรรทัด `>`
  ส่งชื่อที่ตามมาไปชิดขวาตามลำดับ (ภาษา เสียง นาฬิกา) จอแคบ: เมนูหลบจากตัวท้ายก่อน ด้านขวาอยู่ครบ ไม่มีอะไรทับกัน
  `FORM.bar_hit` คืนชื่อของทุกช่อง (`start`, `clock`...) โปรแกรมตัดสินเองว่าคลิกแล้วทำอะไร; เปลี่ยนคำช่องเดียว (นาฬิกาทุกนาที):
  `live.set_text("top", menu::set_bar_words(เดิม, "clock", &phai_surface::when::clock(วินาที)))`
  วันเวลาไทย `phai_surface::When` (เวลาไทย UTC+7 ปี พ.ศ.): `clock()` = `อา. 6 ธ.ค.  14:05`, `day_words()`, `long_words()`,
  `till_next_minute()`
  **สิ่งที่โปรแกรมบอกแถบตอนรัน** (2026-12-08 ยกจากแถบของ phai-display ที่เขียนในโค้ด; ใช้จริง `phai-display/src/topbar.phf`):
  `live.bars.insert(id, menu::Bar { on, faint, warn, ringed, under, hidden, levels, tabs, text_k })` ตามชื่อช่อง:
  `on` สว่างเหมือนเมนูเปิด (ไผ่ตอนแผงโปรแกรมเปิด) · `faint` จาง (เสียงปิด) · `warn` ไอคอนสีอำพัน (แบตเตอรี่ใกล้หมด) ·
  `ringed` มีกรอบ (ไดรฟ์ที่ถอดได้) · `under` ขีดสั้นใต้ไอคอน (Caps Lock ใต้ A) · `hidden` ไม่แสดงและไม่กันที่ (ไม่มีแบตเตอรี่) ·
  `levels` ระดับ 0-1 เติมในไอคอนแบบแบตเตอรี่ · `tabs` หน้าต่างที่เปิดเป็นแท็บต่อจากช่องซ้าย (`menu::BarTab { name, words, icon,
  front, faint }`; กว้าง 72-136 ที่ไม่พอไม่มีแท็บ; ไอคอนสีของโปรแกรมจาก `Painter::app_icon`; `bar_hit` คืนชื่อแท็บ) ·
  `text_k` ที่ของช่องโตตามขนาดตัวอักษรของเดสก์ท็อป · สีไอคอนเขียนในฟอร์มได้: `@mark-18:accent` (สีเน้นของธีม; ขนาดจากท้ายชื่อ
  `-18`) · เปลี่ยนไอคอนช่องเดียว `menu::set_bar_icon(เดิม, "sound", "mute-16")` · `class = "menubar top"` วางบนกระจกฝ้าเต็มความกว้าง
  (แถบบนสุดของเดสก์ท็อป) · เมนูที่ห้อยจากช่องวาดช่องนั้นซ้ำบนแผ่นของมันได้: `menu::draw_bar_title` · ช่องว่าง จุด
  จุลภาค ทวิภาค กินที่ครึ่งตัวอักษร (นาฬิกาไม่กว้างเกินคำ) · ฟอร์มของ Phai OS สูงได้ตั้งแต่ 16 (แถบ) ฟอร์มหน้าต่างยัง 30
- **ริบบอน** (2026-12-07, session ของ phai-office สำหรับใบไผ่ เจ้านาย: "ให้มันยิ่งใหญ่อลังการงานสร้าง"; แบบ Word):
  `kind = "panel"` `class = "ribbon"` ข้อความบอกทั้งหมด บรรทัด `[หน้าแรก]` เป็นแท็บ `[ไฟล์ | file]` แท็บที่เปิดเมนู `file`
  ของโปรแกรม (ที่ของ Backstage) บรรทัดไม่เยื้องเป็นกลุ่ม (`คลิปบอร์ด | clipboard_more` = id ที่ลูกศรมุมกลุ่มส่ง) บรรทัดเยื้องเป็นคำสั่ง
  `ชนิด id | คำ | ไอคอน [| กว้าง]` ชนิด `big` (ไอคอนใหญ่ คำข้างล่าง) `small` (ซ้อนได้สามในหนึ่งคอลัมน์) `icon` (ไอคอนเปล่า คำเป็นป้าย)
  (ชื่อปุ่มใหญ่ขึ้นบรรทัดสองตรงเว้นวรรค: `แทรก เชิงอรรถ` ผู้ออกแบบเลือกที่ตัดเอง ไม่ตัดกลางคำไทยด้วยการเดา ไม่มีเว้นวรรคก็บรรทัดเดียว) `box` (ช่องที่เปิดเมนู เช่นฟอนต์) `check` (ติ๊ก) `gallery id | ก/ข/ค | กว้าง` (การ์ดให้เลือก มีตัวอย่าง กขค Aa); หลังชนิด `+` = ปุ่มแยก
  (ส่วนหลักทำคำสั่ง ลูกศรเปิดเมนู) `*` = ทั้งปุ่มเปิดเมนู; หลายตัวในแถวเดียวคั่นด้วย `;` บรรทัด `-` ขึ้นคอลัมน์ใหม่
  `number id | คำ | ไอคอน [| กว้าง]` (2026-12-13, เอกสารไผ่: เยื้อง ระยะห่าง ขนาดเซลล์ แบบ Word) ไอคอน คำ ช่องตัวเลข แล้วปุ่ม − +; ตัวเลขที่แสดง
  = `RibbonState::boxes["id"]` (`"1.27 ซม."`) − ส่ง `id:down` + ส่ง `id:up` คลิกที่อื่นของมันส่ง `id` (โปรแกรมเปิดหน้าต่างของมัน); อยู่ใน `off` = เงียบ
  ไอคอนสีเป็นชุดของ Studio เอง `crates/phai-surface/ribbon-icons/*.svg` (257 ตัว ไล่สีมรกต ฟ้า อำพัน กุหลาบ ม่วง; `currentColor` = สีคำของธีม
  กระดาษขาวมีขอบสีคำ หมึกบนกระดาษ `#33443c`) `phai-icon contact ribbon-icons OUT.png 16 32` วาดทั้งชุดบนพื้นมืดและสว่างให้ตรวจ
  ไอคอนเส้นสีเดียว (2026-12-14, เอกสารไผ่ look-bai 21): ธีมใส่ `:root { --icon-style: line; }` (ตัวแปรมาตรฐาน; ไม่ใส่หรือ `colour` = ไอคอนสี) ทุกไอคอนชุดนี้ที่ฟอร์มวาด (ribbon เมนู หน้าไฟล์ หน้าต่าง แถบสถานะ) เป็นเส้นสีของคำ สีขาวที่เจาะในรูปยังขาว ส่วนที่สีมีความหมายใส่ `data-keep="1"` ใน SVG (แถบสีแบบอักษร สีเน้น แรเงา สีหน้า ชุดสี ไม่มีสี) คงสีของมัน (`ribbon::line_svg`, `set_icon_style`)
  เพิ่ม 2026-12-14 (เอกสารไผ่): แถวการ์ดในเมนู `.class("named")` มีชื่อใต้การ์ด (ธีมแบบ Word) · ส่วนของหน้าต่างชนิด `value` = ตัวเลขที่อ่านออกมา (เข้ม ตัวหนา ชิดขวา: จำนวนคำ) · `label` ของฟอร์ม Phai ใส่ `on_click` ได้ (คลิกแถบสถานะ; ฟอร์ม Windows ยังไม่ได้) · `Doc::set_across(n)` หน้าเรียงข้างกัน n หน้า (หลายหน้า โหมดการอ่าน)
  สิ่งที่โปรแกรมบอก: `live.ribbons["<id>"]` (`RibbonState`): `tab` แท็บที่แสดง, `on` ปุ่มที่กดค้าง (ตัวหนา ชิดซ้าย ติ๊ก),
  `off` ใช้ไม่ได้ตอนนี้, `boxes` คำในช่อง (ฟอนต์ตรงเคอร์เซอร์), `chosen` การ์ดที่เลือกในแต่ละ gallery
  คลิก: `FORM.press_ribbon(area, &mut live, x, y)` จาก `Program::pointer` เปลี่ยนแท็บ/ติ๊ก/เปิดเมนูกลุ่มที่พับเอง แล้วคืน `RibbonPress`:
  `Command(id)` (การ์ด = `"<gallery>:<n>"`) `Menu(id, ที่)` (เปิด `menu_named(id)` ใต้ `ที่`) `More(id)` `Shown`; คำของคำสั่ง
  `FORM.ribbon_words(&live, id)`; ชี้แล้วสว่างเอง หน้าต่างแคบ: gallery หดก่อน แล้วกลุ่มจากขวาพับเป็นปุ่มเดียวที่เปิดเมนูคำสั่งของกลุ่ม
  **แท็บตามบริบท** (Word: หัวกระดาษและท้ายกระดาษ, เค้าโครงตาราง, รูปแบบรูปภาพ; 2026-12-08): `[เค้าโครงตาราง | context:table]` (หรือ
  `[ชื่อ | context]` id = ชื่อ) ซ่อนจนโปรแกรมบอก: `RibbonState::set_contexts(&spec, &[("table", false), ("hf", true)])` เรียกทุกครั้งที่จุดไฟ ribbon
  (`spec` = `ribbon::spec(ข้อความ)`; ids เดิมซ้ำไม่เปลี่ยนอะไร) `true` = เลือกแท็บนั้นเองตอนมันเพิ่งโผล่ (ครั้งเดียว ผู้ใช้ไปแท็บอื่นได้);
  แท็บที่หายไปตอนที่เลือกอยู่ แท็บเดิมก่อนหน้ากลับมา วาดคำสีเน้น (accent) มีแถบสีเหนือแท็บตามบริบทที่ติดกัน; หน้าต่างแคบ: แท็บหดก่อน
  แล้วแท็บธรรมดาที่ไม่ได้เลือกหลุดจากแถวทางขวา (แท็บเมนูกับแท็บตามบริบทอยู่) ควรเขียนแท็บตามบริบทไว้ท้ายสุดของข้อความ
  **KeyTips** (ตัวอักษรบอกแป้นแบบ Word; 2026-12-08 session ของ phai-office สำหรับใบไผ่): กด Alt แล้วปล่อย (หรือ F10) มีตัวอักษรบนแท็บ
  พิมพ์ตัวของแท็บ แท็บนั้นแสดงพร้อมตัวอักษรบนทุกคำสั่ง พิมพ์ตัวของคำสั่งเท่ากับคลิกมัน (สองตัวอักษร: ตัวแรกกรอง ตัวที่สองเลือก) Esc ถอย
  ทีละชั้น Alt/F10 อีกครั้ง คลิก หรือแป้นอื่นที่ไม่ใช่ตัวอักษรเก็บไป Alt+H ไปที่ตัวของแท็บ H เลย ตัวอักษรของผู้ออกแบบเป็นส่วนของมันเอง
  ขึ้นต้น `^` (หนึ่งถึงสามตัว): แท็บ `[หน้าแรก | ^H]` คำสั่ง `icon bold | ตัวหนา | bold | ^1` ลูกศรมุมกลุ่ม `ฟอนต์ | font_more | ^FN` gallery
  ต่อท้ายความกว้าง; คำสั่งที่ไม่มีได้ตัวอักษรจาก id ของมัน (ตัวเดียวถ้าไม่มีอื่นขึ้นต้นเหมือน ไม่งั้นสองตัว ไม่มีตัวใดเป็นต้นของอีกตัว)
  ตัวอักษรตามตำแหน่งแป้น (ภาษาไทยก็ใช้ได้: phai-app ให้ตำแหน่งแป้นแบบ US) ทั้งหมดนี้อยู่ใน `crates/phai-surface/src/keytips.rs`;
  โปรแกรมเปิดใช้ด้วย `Program::keytips() -> true` แล้วทำสิ่งที่เลือกใน `Program::ribbon(press)` (เหมือนที่คลิกได้ `RibbonPress`)
  phai-app ทำส่วนแป้นให้ (`keytip_key`, `alt_key`); Form: `show_ribbon_tips`, `ribbon_tip_key`, `hide_ribbon_tips`, `ribbon_tips_shown`
  ตัวอย่าง: `phai-office/apps/phai-bai/src/bai.phf` (แท็บ หน้าแรก แทรก ออกแบบ เค้าโครง อ้างอิง ตรวจทาน มุมมอง)
- **Backstage (หน้าไฟล์)** (2026-12-07, session ของ phai-office สำหรับใบไผ่ แบบหน้า File ของ Word): `kind = "panel"`
  `class = "backstage"` เต็มหน้าต่าง ซ่อนไว้จนกดไฟล์ ข้อความบอกแถบข้าง บรรทัดละรายการ `id | คำ | ไอคอน` (ไม่มีไอคอนก็ได้)
  `-` เส้นคั่นกลุ่ม `>` ที่ตามมาไปอยู่ล่างสุด ลูกศรกลับอยู่บนสุดเสมอ id `home` `new` `open` `info` เป็นหน้าที่มันวาดเอง
  (หน้าแรก: สร้าง + แม่แบบเรียงแถว แม่แบบเพิ่มเติม → ช่องค้นหาไฟล์ แท็บ ล่าสุด/รายการโปรด รายการไฟล์ ชื่อ โฟลเดอร์แบบ
  `D: » Project.Rust » ...` วันที่แก้ไขแบบ "10 ชม. ที่แล้ว" หมุดปัก ไฟล์ที่หายไปจางมี ×; สร้าง: แม่แบบทั้งหมด; เปิด: เรียกดู… แล้วรายการไฟล์;
  ข้อมูล: บรรทัดที่โปรแกรมให้) id อื่นเป็นคำสั่งของโปรแกรม
  สิ่งที่โปรแกรมบอก: `live.backstages["<id>"]` (`BackstageState`): `files` (`RecentFile { path, modified, pinned, gone }`,
  `look()` อ่านเวลาจากดิสก์ตอนเปิด), `templates` (ตัวแรกคือเอกสารเปล่า), `info`, `note` (บรรทัดล่างของหน้า), `page`
  เปิด/ปิด: `FORM.open_backstage(&mut live, id)` ซ่อนทุกอย่างที่เหลือจนปิด (คลิก ปุ่ม ล้อ ไม่ทะลุไปข้างใต้) `FORM.close_backstage`
  คืนของที่ซ่อนและคีย์บอร์ด; `live.backstage_open(id)`; คลิก `FORM.press_backstage` จาก `Program::pointer` คืน `BackstagePress`:
  `Back` (ปิดให้แล้ว) `Command(id)` `OpenFile(path)` `Template(i)` `Browse` `Pinned(path, เปิด/ปิด)` `Forgot(path)` `Shown`;
  ปุ่ม `FORM.backstage_key` (พิมพ์ = ค้นหาแบบไทยของ `find`, ↑ ↓ Home End เลื่อน; Escape Enter เป็นของโปรแกรม) ล้อ `FORM.scroll`
  สปริง `<ฟอร์ม>.<id>#bs.r3` ... วาดเฉพาะแถวที่เห็น รับไฟล์ได้หลายพัน หน้าต่างแคบแถบข้างเหลือไอคอน
  **หน้าของโปรแกรมเอง** (2026-12-08, session ของ phai-office สำหรับหน้าพิมพ์ของใบไผ่ แบบหน้า Print ของ Word; `backstage/sheet.rs`):
  โปรแกรมใส่ `Sheet` ลงใน `live.backstages["<id>"].set_sheet(..)` id ของมันคือ id ของรายการในแถบข้าง (`print`) คลิกรายการนั้นแสดงหน้า
  และได้ `BackstagePress::Page(id)` (เติมค่าใหม่ได้) หรือเปิดตรงๆ ด้วย `st.page = "print"` (Ctrl+P) หน้ามีคอลัมน์ของชิ้น (`Piece`) บนลงล่าง
  `.beside()` วางข้างชิ้นก่อน (สำเนาข้างปุ่มพิมพ์): `Piece::heading` (คำหนาพร้อมเส้น) `words` `big(id, คำ, ไอคอน)` (ปุ่มใหญ่ไอคอนบนคำ →
  `Pressed(id)`) `number(id, ป้าย, ค่า, ต่ำสุด, สูงสุด)` (ช่องตัวเลขมีลูกศร พิมพ์เลขไทยได้ → `Changed(id)`) `text(id, ป้าย, ค่า, คำเมื่อว่าง)`
  `pick(id, vec![Choice::new(ไอคอน, คำ, บรรทัดที่สอง)], เลือก)` (แถวไอคอนสีกับสองบรรทัด คลิกเปิดเมนูแถวสองบรรทัดใต้มัน `Pick(id)`;
  แถวที่เลือกมาถึง `Program::menu("<id>=<n>")` ให้เรียก `FORM.backstage_choose(&mut live, id)` เก็บไว้และได้ id ของ pick คืน)
  `link(id, คำ)` (คำสีเน้น → `Pressed(id)`) `.off(true)` จาง; อ่านค่า `sheet.number(id)` `text_of` `chosen` ตั้ง `set_text`
  `set_chosen` `set_options` (เช่นสถานะเครื่องพิมพ์ใหม่). ตัวอย่าง (`Preview::new(id, ขนาดแต่ละหน้า)`): หน้าบนพื้นเทา ใหญ่เต็มที่หรือตาม
  ซูม ข้างล่าง ◀ [n] จาก N ▶ (ช่องพิมพ์เลขหน้า) มุมขวาล่าง แถบเลื่อนซูม 10%-500% (100% กลาง คลิกหรือลาก `FORM.drag_backstage`
  /`release_backstage` จาก `Program::pointer`) − + และปุ่มทั้งหน้า; ล้อเลื่อนเปลี่ยนหน้า (หน้าใหญ่กว่าที่เห็นเลื่อนดูก่อนแล้วไปหน้าถัดไป)
  ← → Home End เปลี่ยนหน้าเมื่อไม่มีช่องถือแป้น; เนื้อหน้าโปรแกรมวาดเองผ่าน `Program::paint_part(painter, id ของตัวอย่าง, ที่ของกระดาษ)`
  (`draw_over_with`) ปุ่มที่หน้าใช้: `FORM.backstage_typed` คืน `Option<BackstagePress>` (`backstage_key` คืน bool เหมือนเดิม)
  หน้าต่างแคบตัวอย่างหายไปคอลัมน์เต็มหน้า เตี้ยคอลัมน์เลื่อนด้วยล้อ หน้าพันหน้าวาดเฉพาะหน้าที่เห็น
  เมนูแถวสองบรรทัด (ใช้ได้ทุกเมนู): `MenuItem::new(id, คำ).icon(ไอคอนสี).detail("บรรทัดที่สอง")` สูงสองบรรทัด ไอคอนสี 32
  ไอคอนใหม่สำหรับหน้าพิมพ์: `print-one-side` `print-two-sides` `print-flip-short` `collated` `uncollated` `portrait` `landscape`
  `pages-custom` `pages-per-sheet`
  ยังไม่มี: หน้า แชร์ บัญชี ตัวเลือก (เป็นคำสั่งให้โปรแกรม) หน้าสร้างยังเลื่อนไม่ได้ ภาพแม่แบบจริง คำภาษาอังกฤษ; ตัวอย่างที่ซูมกว้างกว่าที่เห็น
  ยังเลื่อนซ้ายขวาไม่ได้ (อยู่กลาง ขอบสองข้างถูกตัด)
  ตัวอย่าง: `phai-office/apps/phai-bai/src/bai.phf`, `phai-office/apps/phai-bai/src/bai/print.rs`
- **Task pane (บานข้าง)** (2026-12-07, session ของ phai-office สำหรับบานช่วยเหลือของใบไผ่ แบบ Task pane ของ Word; spec-office `TaskPane`):
  `kind = "panel"` `class = "taskpane"` `anchor = "top right bottom"` ซ่อนไว้จนโปรแกรมเปิด (`live.hidden.insert(id)` ตอนเริ่ม) bounds คือที่ของมัน
  ตอนกว้างตามที่ฟอร์มวาง (ชิดขอบขวาของ panel) ข้อความของ panel บรรทัดแรก `ชื่อ | คำในช่องค้นหาเมื่อว่าง` (`ช่วยเหลือ | ค้นหาความช่วยเหลือ`)
  **บานที่เปิดอยู่แย่งที่จาก control ข้างๆ แบบ Word** (2026-12-07 `Form::layout_live(area, &live)`: control ที่แถวซ้อนกับบานถูกวางเหมือนหน้าต่างแคบลงเท่าความกว้างบาน
  — เอกสารที่ anchor สองข้างแคบลง แถบเลื่อนที่ anchor ขวามาซ้าย; ริบบิ้นข้างบนและแถบสถานะข้างล่างไม่ถูกแตะ; ไม่มีบานเปิด = `layout` เดิมทุกพิกเซล;
  ทุกที่ที่วาด/คลิก/ล้อ/ตัวชี้ที่มี `Live` ใช้ตัวนี้ โปรแกรมที่วาดเองใช้ `FORM.rect_live(area, &live, id)`) **บานชิดซ้าย** = `anchor = "top left bottom"`
  (anchor ซ้ายอย่างเดียว; ไม่ใช่ class ใหม่) ขอบที่ลากคือขอบขวา เปิดได้สองบานพร้อมกัน (ซ้ายและขวา) คีย์บอร์ดเป็นของบานที่เปิด/คลิกล่าสุด
  **บานชิดล่าง** (2026-12-11, session ของ phai-office สำหรับบานหน้าต่างตรวจทานแนวนอนของ Word) = `anchor = "left right bottom"` (ยึดล่าง ไม่ยึดบน;
  `taskpane::sits_bottom`) อยู่ที่ก้นของ panel สูงเท่า panel หรือที่ผู้ใช้ลาก (`width` เก็บความสูงของบานล่าง) 120 ถึง 3/5 ของความสูงหน้าต่าง (`taskpane::heights`)
  ไม่สูงเกินขอบบนของหน้าต่าง; control ที่ทั้งแถวและคอลัมน์ซ้อนกับบาน (เอกสาร) ถูกวางเหมือนหน้าต่างเตี้ยลงเท่าความสูงบาน แถบสถานะใต้บานอยู่ที่เดิม;
  บานซ้าย/ขวาที่เปิดอยู่ข้างแถวของมันทำให้บานล่างแคบลง (อยู่ใต้เอกสารเท่านั้น ข้างบานนำทาง แบบ Word); ขอบที่ลากคือขอบบน ตัวชี้เป็นลูกศรขึ้นลง
  ลากด้วย `FORM.drag_taskpane_to(area, &mut live, x, y)` (บานข้างตาม x บานล่างตาม y; `drag_taskpane(x)` เดิมยังใช้กับบานข้างได้ ไม่ขยับบานล่าง)
  บานยังกัน control ใต้มันไม่ให้เอื้อมถึง (`Form::pane_over`: `hit` `hit_any` `bar_hit` `ribbon_hit` `press_ribbon` `text_box` `press_list` `click_combo`
  `click_check` `doc_box` `launcher_box` `dock_hit` `chip_hit` `tab_hit` ล้อ แสงใต้ตัวชี้ และรูปตัวชี้ไม่ทะลุ) `FORM.pane_rect(area, &live)` คือที่ของบาน (None: ไม่มีบานเปิด)
  สิ่งที่โปรแกรมบอก: `live.taskpanes["<id>"]` (`TaskPaneState`): `rows` (`PaneRow::new(id, ชื่อ, คำที่ค้นหาด้วยแต่ไม่แสดง)`) (`.indented(n)` เยื้องตามระดับ ก้าวละ 14px ไม่เกิน 1/3 ของแถว; `current` = แถวที่ผู้ใช้อยู่ วาดสว่างและหนา), `page`
  (`PanePage { title, paragraphs }`; ย่อหน้าขึ้นต้น `• ` เป็นหัวข้อย่อยที่เยื้องบรรทัดต่อ; `state.show(page)` / `state.back()`), `search`, `searching`, `plain` (รายการที่แถวพาไปที่ใดที่หนึ่ง ไม่เปิดหน้า: ไม่วาดลูกศร ›; เช่นหัวเรื่องของบานนำทาง)
  (ช่องค้นหามีคีย์บอร์ด), `top` `page_top`, `width` (ที่ผู้ใช้ลากไว้ จำไว้ใน Live ตอนปิดแล้วเปิดใหม่ก็กว้างเท่าเดิม), `open`
  เปิด/ปิด: `FORM.open_taskpane(&mut live, id)` (ช่องค้นหารับคีย์บอร์ด) `FORM.close_taskpane`; `live.taskpane_open(id)`; `FORM.taskpane_typing(&live)`
  คลิก `FORM.press_taskpane` จาก `Program::pointer` คืน `TaskPanePress`: `Close` (ปิดให้แล้ว) `Row(id)` (โปรแกรมเรียก `show(page)`) `Shown`;
  ลากขอบด้านเอกสาร (ซ้ายของบานขวา ขวาของบานซ้าย กว้าง 5px ตัวชี้เป็นลูกศรซ้ายขวา) `press_taskpane` จับขอบ → `FORM.drag_taskpane(area, &mut live, x)` ตอน `Pointer::Move` →
  `FORM.release_taskpane` ตอน `Pointer::Up`; กว้างได้ 220 ถึง 3/5 ของหน้าต่าง (`taskpane::limits`); ปุ่ม `FORM.taskpane_key` (เฉพาะตอนช่องค้นหามีคีย์บอร์ด:
  พิมพ์ = ค้นหาแบบไทยของ `find` จาก ชื่อและคำที่ซ่อน, บนหน้าบทความพิมพ์แล้วกลับไปรายการ, Backspace ตอนไม่มีคำค้นบนหน้าบทความ = กลับ, ↑ ↓ Home End เลื่อน;
  Escape Enter เป็นของโปรแกรม) ล้อ `FORM.scroll` (3 แถว/บรรทัดต่อรอบ) สปริง `<ฟอร์ม>.<id>#tp.<ส่วน>` (`edge` `close` `back` `search` `r3`)
  วาดและวางเฉพาะแถว/บรรทัดที่เห็น (100,000 แถวทดสอบ) บทความตัดบรรทัดครั้งเดียวต่อความกว้างแล้วจำ (สูงสุด 300 ย่อหน้า ย่อหน้าละ 4,000 ตัวอักษร 5,000 บรรทัด)
  คำของ panel บรรทัดแรก `ชื่อ | คำในช่องค้นหาที่ว่าง | คำของรายการที่ไม่มีแถว` (ส่วนที่สามไม่ใส่ = "ยังไม่มีหัวข้อ")
  **แถวมีปุ่มตา ลากสลับที่ และพิมพ์ชื่อในที่** (บานหน้าต่างการเลือกของ Word; 2026-12-09 ใบไผ่): `PaneRow::with_eye(shown)` → ปุ่มตาท้ายแถว (`eye-16`/`eye-off-16`, ชื่อจาง
  เมื่อซ่อน) คลิกได้ `TaskPanePress::Eye(id)`; `state.reorder = true` → กดแถวแล้วลากเกินหนึ่งในสามของแถว = ลาก (เส้นสีเน้นตรงที่จะวาง) `FORM.move_taskpane_row(&mut live, y)`
  ตอน `Pointer::Move`, `FORM.drop_taskpane_row(area, &mut live)` ตอน `Pointer::Up` (ก่อน `release_taskpane`) คืน `Moved(id, ก่อนแถวที่ index นี้ใน rows; rows.len() = ท้ายสุด)`
  (วางที่เดิม/กดไม่ลาก = None; รายการที่ค้นหาหรือเลื่อนอยู่ใช้แถวที่เห็นตรงนั้น); `FORM.rename_taskpane_row(&mut live, pane, row)` (F2/ดับเบิลคลิก โปรแกรมเรียก) → ช่องพิมพ์ในแถว
  `taskpane_key` รับตัวอักษร/Backspace (ไม่เกิน 255), `FORM.finish_taskpane_rename` (Enter) คืน `Renamed(id, ชื่อ)` (ว่างหรือเหมือนเดิม = None),
  `FORM.cancel_taskpane_rename` (Escape); กดแถวอื่นระหว่างพิมพ์ = เก็บชื่อ; `taskpane_typing` จริงระหว่างพิมพ์ชื่อ สปริงปุ่มตา `e3`
  ยังไม่มี: ปุ่ม ▾ ย้าย/ปิด บนหัวบาน, ลิงก์ในบทความ, ตารางในบทความ, CSS ของธีม (ใช้สีธีม), ปุ่ม "แสดงทั้งหมด/ซ่อนทั้งหมด" และ ▲▼ บนหัวบาน
- **ตารางคำนวณ (grid ของฟอร์ม Phai OS)** (2026-12-08, session ของ phai-office สำหรับปล้องไผ่; spec-plong `SheetGrid`):
  `kind = "panel"` `class = "sheet"` (`phai_surface::grid`) หัวคอลัมน์ A ถึง XFD หัวแถว 1 ถึง 1,048,576 เส้นตาราง แถบเลื่อนสองแถบ
  **วาดและถามเฉพาะเซลล์ที่เห็น**: โปรแกรมไม่ให้ทั้งชีต แต่ตอบ trait `grid::Cells` (`shown(At) -> Option<Shown>` คำ การจัดซ้าย/กลาง/ขวา ตัวหนา
  สีคำ สีพื้น เป็นตัวเลขไหม; `extent()` แถวและคอลัมน์สุดท้ายที่มีข้อมูล; `filled`, `source` = สูตรหรือค่าที่พิมพ์ไว้ สำหรับ F2)
  ชั้นของการวาด: ฟอร์มวาดกระดาษ เส้น หัวแถวคอลัมน์ (ส่วนที่เลือกสว่าง) แถบเลื่อน → โปรแกรมเรียก `FORM.draw_grid_cells(p, area, &live, id, &cells)`
  ใน `paint` (คำในเซลล์: ตัวเลขชิดขวา ยาวเกินช่องเป็น `###`; คำชิดซ้ายล้นไปช่องว่างข้างๆ หยุดที่ช่องที่มีข้อมูล เส้นตารางใต้คำที่ล้นถูกซ่อน) →
  `draw_over` วาดช่วงที่เลือก (เซลล์ที่ใช้งานเป็นสีขาว กรอบสองพิกเซล จุดมุม) และช่องพิมพ์บนเซลล์
  สถานะ: `live.grids["<id>"]` (`grid::Grid`): `top` `left` (แถว/คอลัมน์แรกที่เห็น) `active` `anchor` `end` (`selection()`, `many()`, `chosen(at)`,
  `whole_cols()`), `widths` `heights` (ต่างจาก `col_w` 64 / `row_h` 20; `set_width` 0 ถึง 1,790 `set_height` 0 ถึง 546; 0 = ซ่อน ข้ามได้ครั้งละไม่เกิน `SCAN`),
  `extent` (ให้แถบเลื่อนรู้ว่าข้อมูลถึงไหน), `editing` (`Editing { at, edit: Edit, arrows_move }`), `gridlines`
  คีย์: โปรแกรมแปลงเป็น `GridKey` แล้วเรียก `FORM.grid_key(area, &mut live, id, k, shift, ctrl, &cells)` คืน `grid::Did`: `Moved` `Began` `Typed`
  `Commit { at, text }` (เก็บค่า; ตารางเลื่อนไปแล้ว) `Cancelled` `Clear` (Delete) `Scrolled` `Sized`; ลูกศร Shift+ลูกศร (ขยายช่วง เซลล์ที่ใช้งานอยู่กับที่)
  Ctrl+ลูกศร (ขอบของข้อมูล ไม่ไล่ทีละเซลล์เกินข้อมูล) Tab Enter (Shift กลับ) Home Ctrl+Home Ctrl+End End PageUp PageDown Ctrl+A (`GridKey::All`) F2
  (แก้ค่าเดิม ลูกศรเลื่อนในคำ) พิมพ์ตัวอักษร = เริ่มพิมพ์ทับ (ลูกศรจบและเลื่อน) Backspace = เริ่มพิมพ์จากว่าง Escape ยกเลิก; ไทยเคอร์เซอร์หยุดทั้งตัว
  เมาส์: `FORM.press_grid(area, &mut live, x, y, shift, &cells)` (รับคีย์บอร์ด; เซลล์ หัวคอลัมน์/แถว = ทั้งคอลัมน์/แถว มุม = ทั้งชีต ขอบหัว = ลากขนาด
  แถบเลื่อน; คลิกซ้ำเร็วๆ ที่เดิม = พิมพ์ในเซลล์; คลิกที่อื่นตอนพิมพ์ = `Commit` ก่อน) → `FORM.drag_grid(area, &mut live, x, y)` ตอน `Pointer::Move`
  (ลากเลยขอบ = เลื่อนทีละแถว/คอลัมน์) → `FORM.release_grid(&mut live)`; ล้อ `FORM.scroll` (3 แถวต่อรอบ) ตัวชี้ `FORM.grid_hit` + `grid::cursor`
  Tab ของฟอร์มไม่แย่งคีย์จากตาราง ชื่อเซลล์ `grid::name` `parse_name` `parse_range` (`b3`, `$B$3`, `A1:C5`)
  **ลักษณะของเซลล์** (2026-12-07, session ของ phai-office): `Shown` มี `face` (ชื่อฟอนต์) `size` (พิกเซล) `bold` `italic` `underline` `strike`
  `color` `fill` `align` `valign` (`VAlign::Top/Center/Bottom`) `wrap` (ตัดบรรทัดในเซลล์ ไม่ล้นข้าง) `indent` (ขั้นละ 10 พิกเซล)
  `border: Lines { left, right, top, bottom: Option<Line { weight 1-3, color, double }> }` คำวาดผ่าน `Painter::text_styled` (painter ที่ไม่มีตัวเอียง
  วาดตรง) เส้นใต้/ขีดฆ่าเป็นเส้นสีคำ เส้นหนาวางกลางเส้นตาราง เส้นคู่เป็นสองเส้นบาง
  **ผสานเซลล์**: `grid.merges: Vec<(At, At)>` (โปรแกรมตั้งตามชีตของมัน) วาดเป็นช่องเดียว (คำ พื้น ขอบของเซลล์แรก; เซลล์ข้างใต้ไม่ถูกถาม)
  เลือก/คลิก/ลูกศรเข้าไป = ทั้งช่วง (เซลล์ที่ใช้งาน = มุมซ้ายบน) ลูกศรออกจากขอบไกล `merge_at` `area_rect` `merge_rect` (ขนาดจาก `span_px` ไม่ไล่ทีละแถว)
  **ตรึงแนว**: `grid.freeze(rows, cols)` (0, 0 = เลิก; `grid.frozen`) แถวบน/คอลัมน์ซ้ายอยู่กับที่ ที่เหลือเลื่อนต่อจากนั้น (`top`/`left` ไม่ต่ำกว่าที่ตรึง)
  เส้นของแนวตรึงวาดให้เห็น
  **ปุ่มกรอง** (2026-12-08, session ของ phai-office): `grid.filter = Some(grid::Filter { row, first, last, end, on, sorted })` ปุ่ม ▾ ที่มุมขวาล่าง
  ของเซลล์หัวตาราง (`row`, คอลัมน์ `first..=last`) คอลัมน์ใน `on` (กรองอยู่) ได้รูปกรวยสีเน้น `sorted = Some((col, ขึ้น))` ได้ลูกศรเรียง
  หมายเลขแถวของข้อมูล (`row+1..=end`) เป็นสีน้ำเงินเมื่อกรองอยู่ (Excel ทำแบบนี้) กดปุ่มได้ `Did::FilterButton { row, col, at }` (`at` = กรอบปุ่ม
  ให้โปรแกรมเปิดรายการใต้มัน) โปรแกรมเป็นเจ้าของการกรองและแถวที่ซ่อน (ซ่อนด้วยความสูง 0 เหมือนเดิม) `grid.filter_button(r, col)`
  **ตัวกรองของตาราง** (2026-12-08, ปล้องไผ่): `grid.filters: Vec<Filter>` อีกหลายชุด (ตารางละชุด ที่หัวของแต่ละตาราง) วาดและกดได้เหมือน
  `filter` (`Part::Filter(At)`, `Did::FilterButton` บอกแถวด้วย) `grid.filter_of(at)` `grid.filter_button_at(r, at)` ·
  **มดเดิน** (คัดลอก): `grid.copied = Some((a, b))` กรอบเส้นประเดินรอบช่วงที่คัดลอก/ตัด (วาดใน `draw_over` ตาม `phase`) โปรแกรมตั้งและล้าง (Esc)
  **ที่จับเติม**: สี่เหลี่ยมเล็กที่มุมขวาล่างของส่วนที่เลือก (เห็นเมื่อมุมนั้นอยู่ในจอ ตัวชี้เป็นกากบาท) ลากลง/ขวา/ขึ้น/ซ้าย ได้กรอบเส้นประของ
  ส่วนที่จะเติม (`grid::fill_target(a, b, at)`: ตามแกนที่ไกลกว่า ลากกลับเข้าในส่วนที่เลือก = ส่วนที่จะล้าง) ปล่อยแล้ว `grid.take_fill()`
  ได้ `Some((ส่วนเดิม, ส่วนใหม่))` ครั้งเดียว โปรแกรมเติมเอง (ชุดตัวเลข วันที่ สูตร)
  **ซูม**: `grid.zoom` (ร้อยละ 10-400, `ZOOM_MIN` `ZOOM_MAX`) `set_zoom(r, pct)` (เซลล์ที่ใช้งานยังอยู่ในจอ) `zoom_by(r, ขั้น)` (ขั้นละ 10)
  `FORM.zoom_grid(area, &mut live, x, y, ขั้น)` สำหรับ Ctrl+ล้อ; `width`/`height` คืนขนาดที่ซูมแล้ว `own_width`/`own_height` คืนขนาดของโปรแกรม
  (ที่บันทึกลงไฟล์) คำ หัวแถว หัวคอลัมน์ ย่อหน้า ขนาดตัวอักษรขยายตาม ลากขอบหัวได้ขนาดที่ไม่ซูม
  **แถบข้อมูล ไอคอน ลูกศรรายการ วงกลม ข้อความ** (2026-12-08, session ของ phai-office สำหรับปล้องไผ่: การจัดรูปแบบตามเงื่อนไขและการตรวจสอบข้อมูล):
  `Shown.bar = Some(grid::Bar { from, to, color, gradient, border, axis })` แถบใต้คำ (0 ขอบซ้ายของเซลล์ 1 ขอบขวา; `to` น้อยกว่า `from`
  คือค่าลบที่ไปทางซ้ายจากแกน; ไล่สีเป็นแถบละ 4 พิกเซลจางไปทางปลาย; แกนเป็นเส้นประ) `Shown.icon = Some(grid::Icon { shape, color })`
  ไอคอนที่ซ้ายของเซลล์ (`IconShape`: ลูกศร 5 ทิศ ไฟกลม ไฟมีขอบ สามเหลี่ยม ข้าวหลามตัด ธง ถูก ตกใจ กากบาท แบบในวงกลม ดาว 0/1/2
  สามเหลี่ยมขึ้น ขีด สามเหลี่ยมลง แท่งสัญญาณ เสี้ยววงกลม กล่องสี่ช่อง: วาดจากรูปทรงทีละพิกเซล คมทุกการซูม) คำเลื่อนไปหลังไอคอน
  ตัวเลขชิดขวาอยู่ที่เดิม โปรแกรมคิดเองว่าเซลล์ไหนได้แถบยาวเท่าไร ไอคอนอะไร (เฉพาะเซลล์ที่ถูกถาม) ·
  `grid.list_button = Some(at)` ปุ่ม ▾ ข้างขวาของเซลล์ (`list_button_rect`) กดได้ `Did::ListButton { at, rect }` ให้โปรแกรมเปิดรายการ ·
  `grid.circles` วงรีแดงรอบเซลล์ (วาดเฉพาะที่เห็น) · `grid.tip = Some(grid::Tip { at, title, text, beside })` กล่องข้อความเหลืองใต้เซลล์
  (ชื่อเรื่องตัวหนา คำตัดบรรทัด ไม่ล้นจอ; `beside = Some(กรอบรายการ)`: ย้ายไปข้างขวาของรายการที่เปิดอยู่ หรือซ้ายถ้าไม่พอ ไม่ทับกัน) ทดสอบ `data_bars_and_icons_are_drawn_in_their_cells_and_the_words_make_room`
  `every_icon_shape_has_its_own_picture` `a_list_s_drop_arrow_sits_beside_its_cell_and_a_press_names_the_cell`
  ยังไม่มี: แบ่งหน้าต่าง เลือกหลายช่วง (Ctrl+คลิก) ปรับความกว้างพอดีคำ (ดับเบิลคลิกขอบ) คำที่ล้นมาจากคอลัมน์นอกจอ CSS ของธีม
  เติมด้วยการดับเบิลคลิกที่จับ (ลงไปจนสุดข้อมูลข้างๆ)
  ตัวอย่าง: `phai-office/apps/phai-plong/src/plong.phf`
- **แท็บชีต** (2026-12-08 เดียวกัน; spec-plong `SheetTabs`): control `tabs` class `sheets` (โตจาก tabs เดิม ไม่ใช่ control ใหม่) แท็บแบนกว้างตามคำ
  ไม่มีปุ่มปิด แท็บที่แสดงพื้นสีแถบ เส้นสีเน้นใต้คำ `+` ต่อท้าย ชีตมากจนล้น: แท็บที่แสดงอยู่ในแถวเสมอ (`tabs::sheet_places`) คลิก `TabHit::Show(i)` / `New`
  ผ่าน `Program::tab` เหมือนเดิม; ยังไม่มี: ปุ่มเลื่อนแท็บ สีแท็บ ลากสลับ ดับเบิลคลิกเปลี่ยนชื่อ
- **แผงโปรแกรม** (phai-os ข้อ 6, 2026-12-06 ยกจาก `shell::menu` ของ phai-display แบบ Start ของ Windows 11):
  `panel` class `launcher` เต็มที่ของ panel: ช่องค้นหา ปักหมุด ทั้งหมดเป็นการ์ดกลุ่ม (สี่ไอคอน คลิกแล้วเห็นโปรแกรมในกลุ่ม
  และปุ่มกลับ) ไม่มีกลุ่ม = ตารางโปรแกรมทั้งหมด โปรแกรมที่ไม่มีกลุ่มอยู่ใต้ "อื่น ๆ" เลื่อนได้ แถวล่างมีชื่อผู้ใช้ ล็อก
  ออกจากระบบ ปิดเครื่อง ข้อมูลมาจากโปรแกรม: `live.launchers.insert(id, Launcher { apps: vec![launcher::App::new("phai-files",
  "ไฟล์").also("Files").icon("folder").group(3)], pinned, groups, person, .. })`
  คลิก `FORM.click_launcher` (การ์ดและปุ่มกลับทำเอง; คืน `Item::App(i)`, `Lock`, `Logout`, `Power` ให้โปรแกรม),
  ล้อ `FORM.scroll`, ปุ่ม `FORM.launcher_key` (พิมพ์ = ค้นหา, ← → ↑ ↓ เลือก เลื่อนตามให้เห็นเอง, Enter = `KeyDid::Open(i)`;
  Escape เป็นของโปรแกรม), สปริง `<ฟอร์ม>.<id>#app<i>` `#group<k>` `#lock`... มาจาก `FORM.hover_keys`
  ขนาดตัวอักษรของเดสก์ท็อป: `Launcher::text_k` (ขนาดตัวอักษร / 13) ช่อง ช่องค้นหา หัวข้อ แถวล่างโตตาม (`launcher::tx`);
  ความกว้างที่พอดีช่อง `launcher::width_for(launcher::cols(ที่, &l), &l)` · ไอคอนสีของโปรแกรมและเงาเบลอ: painter ให้เองได้
  (`Painter::app_icon`, `Painter::shadow`; painter ที่ไม่มีวาดไอคอนเส้นของไผ่และเงาจางสามชั้น) ใช้จริง: phai-display `programs.phf` (2026-12-08)
  **ค้นหาไทย** (`phai_surface::find`): ไม่สนวรรณยุกต์ ็ ์ ช่องว่าง เลขไทย = เลขอารบิก ตัวพิมพ์ใหญ่เล็ก; พิมพ์ผิดแป้นก็เจอ
  (`phai` ที่พิมพ์ตอนแป้นไทยคือ `ย้ฟร`, เกษมณี) ขึ้นต้นตรงมาก่อน แล้วคำที่ขึ้นต้น แล้วมีอยู่ข้างใน แล้วที่เจอจากแป้นอีกภาษา
  ตัวเนื้อในแผงวาดใน `Painter::clip` (painter ที่ตัดไม่ได้วาดทั้งหมด; `Pixels` และ `Scaled` ตัดได้แล้ว)
- **ปุ่มหยดน้ำ** (Look 2, 2026-12-06, เจ้าของ: "โปร่งใสเหมือนหยดน้ำของ iphone", "เล็ก เรียว"): ปุ่มทุกปุ่ม (ไม่ใช่ `flat`)
  เป็นหยดน้ำใส เห็นสิ่งที่อยู่ข้างหลังโค้งที่ขอบ แสงที่ขอบบน `primary` มีมรกตในน้ำ (`Painter::water`;
  painter ที่มองไม่เห็นข้างหลังวาดสีจางกับขอบแทน) สูงไม่เกิน 30 อยู่กลางที่ของมัน ปุ่มที่สูงกว่า 44 (ปุ่มเครื่องคิดเลข) เต็มที่
  ตัวหนังสือ 13.5 ช่องพิมพ์มุม 8 บรรทัดเดียวที่มีเคอร์เซอร์มีวงสีมรกตหนา 2
- **หน้าตาจาก CSS** (2026-12-06, เจ้านาย: "css ต่างกัน แต่ properties และ method ไม่ต่างกัน"): หน้าตาของฟอร์ม Phai OS มาจาก CSS
  ภาษาเดียวกับ `theme.css` ของฟอร์ม Windows (crate `phai-theme` ตัวเดียวกัน) เป็นชั้น ยิ่งเจาะจงยิ่งชนะ:
  (1) หน้าตาของ Phai OS เอง `crates/phai-surface/themes/phai-glass.css` (2) ธีมที่ฟอร์มชี้ (`theme = "../theme.css"`) (3) หน้าตาของ
  control เอง: BackColor ForeColor BorderColor มุมโค้ง และแท็บ Style (`#ok:hover`) — วันนี้ **Button** ทำแล้ว: `background` โปร่ง
  (alpha < 1) = หยดน้ำสีนั้น ทึบ = แคปซูลทึบมีขอบ `border-color` `border-radius` มุม `color` ตัวหนังสือ `box-shadow: none` ไม่มีเงา
  `:hover` คือที่หยดน้ำพองไปถึงเมื่อชี้ เช่น phai-desk ใช้ปุ่มทึบ: `button { background: #f4f4f5; color: #18181b; border-radius: 8px; }`
  โค้ดที่ Studio เขียนมี `THEME_CSS` `OWN_CSS` และ `sheet()`: โปรแกรมตั้ง `live.css = sheet()` (phai-app ของ phai-os ต้องเพิ่มบรรทัดนี้)
  หน้าออกแบบวาดตามธีมนี้ control อื่นทยอยตามมา (ถัดไป: ช่องพิมพ์ รายการ แผง)
- **รูปเมาส์** (`phai_surface::Cursor`, 2026-12-04): ค่าของ `cursor` ใน CSS Basic UI Level 4 ครบ 35 แบบ ช่องพิมพ์เป็นตัว I เอง
  พื้นที่ที่โปรแกรมวาดบอกเองด้วย `Program::cursor(x, y)` (หน้าเว็บ: ลิงก์เป็นรูปมือ) phai-app แสดงรูปของ Windows ที่ตรงกัน
- **ข้อความเป็นภาษาไทยตรงๆ** (ไม่ผ่าน `t()` และไม่ลงตารางคำแปล) และ `anchor` ใช้ได้เหมือนฟอร์ม Windows
- **โค้ดที่สร้าง** `<name>_ui.rs`: `pub static FORM: phai_surface::Form` (control ทุกตัวเป็นค่าคงที่),
  trait `<Name>Events` มีเมธอดตาม `on_click` แต่ละเมธอดได้ control ที่ถูกคลิก (`sender` แบบ WinForms ปุ่มหลายปุ่มใช้
  เมธอดเดียวกันได้ เช่นปุ่มตัวเลขของเครื่องคิดเลข) และ `clicked(events, control)` เรียกเมธอดของปุ่มที่ถูกคลิก
  `<name>.rs` สร้างครั้งเดียว เป็นของโปรแกรม; `--gen` ไม่เพิ่มบรรทัด `mod` ใน main.rs ให้ (โปรแกรมประกาศเอง)
- **โปรแกรมใช้อย่างไร**: ให้ `Painter` (ผ้าใบ ตัวอักษรไทย ไอคอนของโปรแกรม) แล้ว `phai_surface::draw(painter,
  &FORM, area, &live, springs)`; คลิก: `FORM.hit(area, &live, x, y)` แล้ว `clicked(...)`; ชี้: `FORM.hover_keys`
  ให้สปริงพอง; `FORM.aim(&live, springs)` ให้ pill ตามหน้า; สิ่งที่เปลี่ยนตอนรันอยู่ใน `Live` (ข้อความ ค่า แถวที่เลือก
  สิ่งที่ซ่อน เวลา)
- ตัวอย่างจริง: จัดการเซิร์ฟเวอร์ของ Phai Server `phai-os/crates/phai-display/src/server_manager.phf`
- **หน้าออกแบบวาดเป็นแก้วหยดน้ำ** (2026-12-04, `apps/studio/src/phaiview.rs`): ฟอร์ม Phai บนผ้าใบของ Studio
  วาดด้วย `phai-surface` เหมือนที่ Phai OS วาด (แถบเลือก ปุ่มแคปซูล การ์ด หลอดแก้ว) ตามขนาดจอ ตัวอักษรไทยใช้ของ
  Windows หน้าต่างของ control ยังอยู่ (ว่างเปล่า) จึงเลือก ลาก ย่อขยายได้เหมือนฟอร์มอื่น ลากแล้วเห็นตามไปทันที
  ภาพ: `docs/images/phai-form-designer.png`
- **ไอคอนของโปรเจกต์** (2026-12-04, `apps/studio/src/icons.rs`): ไฟล์ `.phj` บอกโฟลเดอร์ไอคอน
  (`icons = "assets/icons"`; ไม่บอก = `icons`) ข้างในเป็น SVG ของไผ่ `ชื่อ.svg` (24 หน่วย) `16/ชื่อ.svg` (16 px) และ
  `names.txt` (`ชื่อ = ชื่อไทย`) หน้าออกแบบวาดไอคอนจากโฟลเดอร์นี้ด้วย `phai-icon` (ตัววาดเดียวกับ Phai OS ย้ายจาก
  phai-os มาอยู่ใน Studio แล้ว) ช่อง Icon ใน Properties เลือกจากรายการไอคอนของโปรเจกต์
  **Project > นำเข้าไอคอน (SVG)...** นำไฟล์ SVG เข้ามา (เลือกไฟล์เดียว หรือทั้งโฟลเดอร์) ตรวจกับส่วนของ SVG ที่ไผ่รับก่อน
  ไฟล์ที่ไม่ผ่านบอกเหตุผลเป็นบรรทัด ไฟล์ 16 หน่วยไปอยู่ใน `16/` ชื่อใหม่ลง `names.txt` ให้เขียนชื่อไทย
  **Project > ไอคอน...** (2026-12-08, `apps/studio/src/iconedit.rs`) วาดหรือแก้ไอคอนในโฟลเดอร์นี้: ตาราง 24 หน่วย (16 สำหรับ
  `16/` มีภาพ 24 จางๆ ให้วาดตาม) เครื่องมือ เส้น เส้นต่อกัน กรอบ วงกลม ลงจุดทีละหน่วย (Shift ครึ่งหน่วย) ข้างๆ เป็น SVG ให้เขียนเอง
  ภาพ 16 24 32 48 px และคำของตัวตรวจ phai-icon ทีละบรรทัด บันทึกได้เมื่อตัวตรวจผ่านเท่านั้น ชื่อไทยลง `names.txt`
  เมนูของฟอร์ม Phai: หน้าออกแบบเมนูเลือก `glyph` จากไอคอนของโปรเจกต์ ("ชื่อ — ชื่อไทย") และวาดไอคอน 16 px ในเมนู
- **cursor ของโปรเจกต์** (phai-os ข้อ 8, 2026-12-06; เจ้านาย: "ทำชุด cursor ของไผ่เลย ให้ครบ"): `.phj` บอกโฟลเดอร์
  (`cursors = "assets/cursors"`; ไม่บอก = `cursors`) แต่ละไฟล์เป็น SVG ชุดย่อยของ phai-icon สีตายตัวแบบ mark ชื่อตามคำของ
  `cursor` ใน CSS (`default.svg`, `pointer.svg`, `wait.svg`...) จุดชี้อยู่ในคอมเมนต์ `<!-- hotspot X Y -->`
  ตรวจได้ด้วย `phai-icon check assets/cursors/*.svg` (ในโฟลเดอร์ `cursors/` รับสีตายตัวและต้องมี hotspot ในกรอบ;
  `phai_icon::cursor::read_cursor`) control ใดๆ ใส่ `cursor = "pointer"` ได้ (คำของ CSS หรือคำเดิมของฟอร์ม Windows
  `hand` `ibeam`...) ช่อง Cursor ใน Properties ของฟอร์ม Phai เลือกจาก cursor ของโปรเจกต์ หน้าออกแบบวาด cursor นั้นที่มุมขวาล่าง
  ของ control; Studio เขียนลงคลาสเป็น `cursor-pointer` แล้ว `FORM.cursor_at` คืนรูปนั้นเมื่อชี้ (`Control::cursor`)
  phai-display จึงไม่ต้องเดาจาก class เอง
- **`visible = false`** (2026-12-13, คำขอของขลุ่ยไผ่): control ที่ไม่แสดงตั้งแต่เปิด Studio เขียนลงคลาสเป็น `start-hidden` (ไม่ใช่หน้าตา
  ธีมไม่ต้องรู้จัก) แล้ว `FORM.live()` ให้ `Live` ใหม่ที่มี control พวกนั้นใน `live.hidden` อยู่แล้ว โปรแกรมเขียน
  `Live { css: sheet(), ..FORM.live() }` แทน `..Live::default()` และแสดงเมื่อต้องการด้วย `live.hidden.remove("id")` (ซ่อนกลับด้วย `insert`)
- **dock และ genie** (phai-os ข้อ 7, 2026-12-06 ทำด้วยมือใน phai-display ก่อน): `panel` class `dock` = dock แบบ Mac
  กลางล่างของ panel แผ่นแก้ว ไอคอนโปรแกรม เส้นบางคั่น แล้วหน้าต่างที่เปิดอยู่ ไอคอนที่ชี้พอง 1.5 เท่า ข้างๆ 1.3 และ 1.1 แถวแยกให้
  กระจกขยายตาม จุดใต้โปรแกรมที่มีหน้าต่าง (สว่างเมื่ออยู่หน้า) และชื่อเหนือไอคอนที่ชี้ ไอเท็มมาจากโปรแกรม
  `live.docks.insert(id, Dock { items: vec![dock::Item::new("files", "ไฟล์").icon("folder").open(true), ...], programs: 7 })`
  คลิก: `FORM.dock_hit(area, &live, x, y)` ได้ลำดับของไอเท็ม สปริงพองชื่อ `<ฟอร์ม>.<id>#dock<i>` มาจาก `FORM.hover_keys` เอง;
  genie (`phai_surface::genie`): รูปหน้าต่างไหลเข้า/ออกจากไอคอนหรือปุ่ม `genie::rows(from, to, t)` ให้รูปทรงทีละแถวสำหรับผ้าใบใดก็ได้
  `Pixels::genie(pic, w, h, from, to, t)` วาดให้เลย (`t` 0 ถึง 1 ใน `genie::SECONDS` = 3 วินาที เดินกลับคือออกมา)
  หน้าออกแบบแสดง dock ด้วยไอคอนของโปรเจกต์ ตัวที่สองพองเหมือนมีเมาส์ชี้
  (2026-12-08, dock ของ phai-display) class `dock ghost` = ไม่มีแผ่นแก้ว ไอคอนยืนบนพื้นหลังตรงๆ จุดมีวงเข้มรอบให้เห็นบนพื้นใดก็ได้;
  ไอคอนที่ชี้วาดด้วย `Painter::app_icon_lit` (painter ที่มีไอคอนสีให้แสงเรืองแทนเงา) ไอเท็มที่ไม่มีรูปหรือไอคอนแสดงตัวอักษรแรกของชื่อ
  (ข้ามสระหน้า เ แ โ ใ ไ, `dock::first_letter`) ลากไอคอนโปรแกรมไปตามแถว: `dock::slot(r, &dock, x)` บอกช่องที่ใกล้สุด
  (ตัวแรกไม่ย้าย ไม่เลยไปในหน้าต่าง)
- **กล่องถาม (`Dialog`, `live.dialog`)** (2026-12-07, ใบไผ่: ค้นหาและแทนที่ หน้าต่างเดียวแบบ Word): `Dialog { title, message,
  input, buttons, cancel, top }` เดิมใช้ได้เหมือนเดิม; เพิ่ม `fields: Vec<(ป้าย, Edit)>` ช่องพิมพ์หลายช่องเรียงลงมาพร้อมป้าย
  (`focus` คือช่องที่ถือคีย์บอร์ด; Tab / Shift+Tab ย้ายและเลือกคำในช่องนั้นทั้งหมดให้พิมพ์ทับ, คลิกช่องหรือป้ายก็โฟกัส) กับ
  `ticks: Vec<(id, คำ, ติ๊กอยู่)>` กล่องติ๊กใต้ช่อง (คลิกแถวเพื่อกลับค่า) กล่องโตตามของที่ใส่ และอยู่ในหน้าต่างเสมอ: หน้าต่างแคบ
  กล่องแคบลง (ปุ่มแบ่งที่เท่ากัน) หน้าต่างเตี้ยป้ายไปอยู่ข้างช่องและกล่องถูกยกขึ้นให้ปุ่มยังอยู่ในหน้าต่าง; ป้ายยาวถูกตัดด้วย `fit`.
  `Dialog::layout` บอกที่ทุกอย่าง (`DialogLayout`), `hit_part` คืน `DialogHit` (Button / Input / Field / Tick), `focused_mut`,
  `focus_step`, `toggle`, `texts`, `tick_states`. phai-app ส่งคำตอบทั้งหมดผ่าน `Program::dialog_answer(id, fields, ticks)`
  (ค่าตั้งต้นเรียก `dialog(id, ช่องแรก)` ให้โปรแกรมเดิมทำงานต่อได้)
  ตัวเลือกกลม (radio, 2026-12-08, ปล้องไผ่: หน้าต่างจัดรูปแบบตามเงื่อนไข): tick ที่ id เขียน `กลุ่ม=ค่า` เป็นวงกลม เลือกแล้วตัวอื่นในกลุ่ม
  ไม่ถูกเลือก เลือกซ้ำยังอยู่ (`toggle`) โปรแกรมอ่านค่าด้วย `phai_surface::dialog::radio(&ticks, "กลุ่ม")`; หน้าต่างเตี้ยและ tick เกิน 4 ตัว
  วางสองตัวต่อแถว
  หน้าต่างหลายหน้า (2026-12-08, ใบไผ่: หน้าต่างแบบอักษร ย่อหน้า แท็บ ตั้งค่าหน้ากระดาษ เส้นขอบ สัญลักษณ์ ลิงก์ วันที่ วางแบบพิเศษ):
  `Dialog::with_pages(title, vec![DialogPage::new("แบบอักษร").row(vec![DialogPart::list(..), ...]), ...], กว้าง, "cancel", "ok")`
  หน้าละแถบที่หัว (คลิกหรือ Ctrl+PageUp/PageDown, `show_page(i)`) แต่ละแถวแบ่งความกว้างตาม `.weight(n)`; `.off(true)` จาง
  ชิ้น (`DialogPart`, `dialogparts.rs`): `heading` (คำพร้อมเส้น), `words`, `text` (ช่องพิมพ์), `number(id, ป้าย, ค่า, หน่วย, ก้าว,
  ต่ำสุด, สูงสุด, ทศนิยม)` กับ `number_blank` (ช่องตัวเลขมีลูกศรขึ้นลง พิมพ์ "2 ซม." หรือ "1.5 นิ้ว" ก็ได้ `length_points`),
  `choice` (รายการเลื่อนลง), `list(id, ป้าย, รายการ, เลือก, แถว, faces)` (รายการเปิดค้างมีช่องพิมพ์ทับ พิมพ์แล้วเลื่อนตาม;
  `faces = true` เขียนชื่อแบบอักษรแต่ละตัวด้วยหน้าของมันเอง; `.ticks(vec![..])` ช่องติ๊กหน้าแถวละช่อง คลิกช่องหรือ Space
  บนแถวที่เลือกสลับติ๊กและเลือกแถว ได้ `Changed(id)` อ่าน `ListBox.ticks`; `.swatches(vec![สี..])` สี่เหลี่ยมสีหน้าคำแถวละอัน:
  หน้าต่างหมวดทั้งหมดของสารไผ่ 2026-12-10), `colour(id, ป้าย, สี, "อัตโนมัติ")` (ปุ่มสี คลิกเปิดจานสี),
  `tick` (id `กลุ่ม=ค่า` เป็นตัวเลือกกลม), `button` (ปุ่มที่ไม่ปิดหน้าต่าง), `own(id, ป้าย, สูง)` กล่องที่โปรแกรมวาดเอง (ตัวอย่าง)
  ผ่าน `Program::paint_part(painter, id, rect)` ของ phai-app (`draw_over_with` / `dialog::draw_with`)
  กดและพิมพ์: `d.press(painter, area, x, y)` และ `d.key(painter, DialogKey::Edit(..) / Tab / BackTab / Escape / PageUp / PageDown)`
  คืน `DialogPress::{Nothing, Answer(ปุ่มปิด), Changed(id), Pressed(id)}`; คลิกในกล่อง `own` ได้ `Pressed(id)` และ
  `d.own_at = Some((x, y))` จุดในกล่อง (ตารางสัญลักษณ์) อ่านค่า: `text_of`, `number`, `ticked`, `choice_of(กลุ่ม)`, `chosen`,
  `colour`, `part(_mut)`. phai-app: `Program::dialog_changed(id)` เมื่อค่าเปลี่ยน (วาดตัวอย่างใหม่) และ
  `Program::dialog_closed(id, Dialog)` เมื่อปิดด้วยปุ่ม (`phai_app::dialog_values(&d)` ให้ทุกค่าเป็นคำ)
  รูปข้างหัวเรื่อง (2026-12-12, เบราว์เซอร์ไผ่: ไอคอนของแอปในกล่อง "ติดตั้งแอปนี้?"): `d.picture = Some(Picture::new(40, 40, rgba))`
  วาดที่มุมซ้ายบน หัวเรื่องและข้อความเลื่อนไปทางขวาของมัน หัวกล่องสูงพอให้รูป (ไม่เกิน `dialog::PICTURE` = 48 ต่อด้าน
  ใหญ่กว่านั้นไม่เลื่อนคำ); `None` = แบบเดิม
- **หน้าต่างหลายหน้าออกแบบในฟอร์ม (`[[dialog]]`, 2026-12-10, ปล้องไผ่: จัดรูปแบบเซลล์)**: หน้าต่างตั้งค่าไม่ต้องเขียนในโค้ดของโปรแกรม
  เขียนในไฟล์ `.phf` แล้ว Studio เขียน `dialog_<name>()` ให้ใน `_ui.rs` คืน `phai_surface::Dialog` ปุ่มสองปุ่ม id `<name>:cancel` กับ
  `<name>:ok` (คำบนปุ่มตั้งด้วย `cancel` / `ok`, ไม่ใส่ = ยกเลิก / ตกลง) โปรแกรมใส่ค่าที่เปิดด้วยเมธอดของ `Dialog` (2026-12-13,
  ยกจากจัดรูปแบบเซลล์ของตารางไผ่มาไว้ที่ Studio): `set_tick` (วงกลม `กลุ่ม=ค่า` เปิดตัวหนึ่ง ตัวอื่นในกลุ่มดับ) `set_choice_of(กลุ่ม, ค่า)`
  `set_choice` `set_items` `set_number` `set_text` `set_colour` `set_list` `set_off` `set_mixed` `set_picture` `set_page_title`
  (id ที่ไม่มีหรือชนิดไม่ตรง ไม่ทำอะไร ไม่ panic) อ่านค่าเมื่อปิดด้วย `text_of` `number` `ticked` `choice_of` `chosen` `colour` ใน
  `dialog_closed` วาดกล่อง `own` ใน `paint_part` ฟังการเปลี่ยนใน `dialog_changed`
  ```toml
  [[dialog]]
  name = "format_cells"          # ตัวเล็ก ตัวเลข _ : ชื่อฟังก์ชัน dialog_format_cells
  title = "จัดรูปแบบเซลล์"
  width = 640                    # ไม่ใส่ = 440
  top = 60                       # ห่างจากหัวหน้าต่าง (ใต้ ribbon)

  [[dialog.page]]
  label = "ตัวเลข"
  rows = [
    [{ kind = "list", id = "fc_cat", label = "ประเภท", items = ["ทั่วไป", "ตัวเลข"], chosen = 0, rows = 11 },
     { kind = "own", id = "fc_sample", label = "ตัวอย่าง", rows = 44, weight = 2 }],
    [{ kind = "number", id = "fc_dec", label = "ตำแหน่งทศนิยม", value = 2.0, min = 0.0, max = 30.0 }],
  ]
  ```
  ชนิด (`kind`): `heading` `words` (label; ใส่ id ได้ ให้โปรแกรมเปลี่ยนคำตอนเปิดด้วย `set_text`) · `text` (id label text) · `number` (value ไม่ใส่ = ช่องว่าง, text = หน่วย, step min max
  digits) · `choice` และ `list` (items chosen; list: rows faces) · `colour` (auto = คำของแถวไม่มีสี) · `tick` (on; id `กลุ่ม=ค่า` เป็นวงกลม)
  · `button` (ไม่ปิดหน้าต่าง) · `own` (rows = สูงกี่ pixel) ทุกชนิดมี `weight` (ส่วนของความกว้างแถว) และ `off` (จาง); `tick` มี `mixed`
  (สามสถานะ: ติ๊ก ไม่ติ๊ก หรือไม่ทั้งสอง) `colour` มี `no_fill` (มีแถว ไม่มีสี); ทุกชนิดมี `visible = false` (ไม่แสดง ไม่กินที่
  แถวที่ไม่มีอะไรแสดงไม่กินความสูง โปรแกรมแสดงด้วย `set_shown(id, true)` เหมือน Visible ของ control) ภาพบนการ์ดของวงกลมโปรแกรมใส่ด้วย `set_picture` ชนิดที่ไม่มี
  ชื่อซ้ำ ชื่อที่เป็นฟังก์ชันไม่ได้ หรือหน้าต่างที่ไม่มีหน้า Studio ไม่รับพร้อมบอกบรรทัด ยังไม่มี: หน้าออกแบบของ Studio ยังไม่แสดง
  `[[dialog]]` (แก้ในไฟล์ `.phf`) และคำภาษาอังกฤษของหน้าต่าง (`.en.phs`)
- **หน้าของ Backstage ออกแบบในฟอร์ม (`[[sheet]]`, 2026-12-13, เอกสารไผ่: พิมพ์ และ ส่งออก)**: หน้าของโปรแกรมในเมนูไฟล์
  (Backstage) ไม่ต้องเขียนในโค้ด Studio สร้าง `sheet_<name>() -> phai_surface::backstage::Sheet` ให้ โปรแกรมใส่ด้วย
  `State::set_sheet` แล้วเติมค่าด้วย `set_text` `set_value` `set_choice` `set_off` ตัวอย่าง:
  ```toml
  [[sheet]]
  name = "export"
  pieces = [
    { kind = "heading", label = "สร้างเอกสาร PDF" },
    { kind = "words", text = "เก็บเค้าโครง ฟอนต์ และรูปภาพไว้ตามเดิม" },
    { kind = "big", id = "ex_pdf", label = "สร้าง PDF", icon = "pdf" },
    { kind = "pick", id = "ex_kind", choices = [{ icon = "file-save", words = "เอกสารไผ่ (.docp)", detail = "..." }], chosen = 0 },
  ]
  ```
  ชนิด: `heading` `words` (มี id ได้ เพื่อเปลี่ยนคำ) · `big` (ปุ่มใหญ่ มี `icon`) · `number` (`value` `min` `max`) · `text` (`hint`)
  · `pick` (`choices` แต่ละอันมี `icon` `words` `detail`; `chosen`) · `link`; ทุกชนิดมี `beside` (อยู่ข้างชิ้นก่อนหน้า) และ
  `off` (จาง) pick ที่ไม่มี choices โปรแกรมเติมเองตอนรัน (เครื่องพิมพ์) ชนิดที่ไม่รู้จัก ชนิดที่ต้องมี id แต่ไม่มี และ id ซ้ำ
  Studio ไม่รับพร้อมบอกชื่อหน้า กดแล้ว Backstage ส่ง `Press::Pressed(id)` `Changed(id)` `Pick(id)` ให้โปรแกรม
  `words` มีหลายบรรทัดได้ (`\n`) และมี `title` (บรรทัดตัวหนาบนสุด) วางข้าง `big` ด้วย `beside` ได้การ์ดแบบหน้า ข้อมูล ของ Word
  (2026-12-14, เอกสารไผ่) · task pane มีแท็บใต้ช่องค้นหา (`State::tabs`, `Press::Tab`) · drop-down มีภาพหน้าคำ
  (`Dialog::set_pictures`) · `set_choice` ของรายการเลื่อนให้แถวที่เลือกอยู่กลาง · ปุ่มใหญ่ของ ribbon ไอคอน 32 px
  · `list` มี `hint` (คำบอกกลางรายการตอนยังไม่มีแถว แยกบรรทัดด้วย `\n`: ยังไม่มีบุ๊กมาร์ก)
- **ปุ่มที่ใช้ไอคอนสีของ Studio (class `colour`, 2026-12-14, แถบสถานะของเอกสารไผ่)**: `image` ของปุ่มปกติเป็นไอคอนเส้น 16 px;
  ใส่ class `colour` แล้ว `image` เป็นชื่อไอคอนสีใน `ribbon-icons` (เช่น `web-layout`) วาดขนาด 16 px
  งานหน้าต่าง: `Dialog::clear` (ไม่หรี่หน้าต่างข้างหลัง), `dodge` (การ์ดหลบที่ที่ให้), `focus_on(id)`; task pane: `Row::marked`, `State::foot`
- **Backstage (2026-12-13)**: การ์ดแม่แบบแสดงภาพของโปรแกรม (`State::template_pictures`: หน้าแรกจริงของแม่แบบ ย่อให้พอดีการ์ด
  ครั้งเดียว) การ์ดขนาด 104x146 หน้าเปิดมีที่ ล่าสุด / เครื่องนี้ (`Press::ThisPc`, โปรแกรมสั่ง
  `Order::PickFilesIn { at: Folder::Documents }`) / เรียกดู
- ยังไม่มี: กระจกบน Windows เป็นสีเข้ม ไม่ฝ้าเหมือนบนเครื่องจริง; ปุ่มยังไม่พองเด้งตอนชี้ในหน้าออกแบบ; ไอคอนที่
  โปรเจกต์ไม่มีใช้ไอคอน Windows ที่ใกล้เคียงแทน

### หน้าตาของเมนูจาก CSS (`menu`, `menu:hover`; เมนูคลิกขวาของ Phai Desktop 2026-12-08)

- เมนู (`live.menu`) วาดตามธีมของฟอร์ม (`live.css`) kind `menu` อยู่ในมาตรฐานของธีมแล้ว (Theme Editor: "เมนู"):
  `border-radius` (0 = เหลี่ยม), `background`, `backdrop-filter: blur()` (แก้วฝ้า มืดเท่า alpha ของ background, `Painter::frost`),
  `border-color` (เส้น 1 px รอบ), `color`, `icon-color`, `font-size`; `menu:hover { background }` = แถบใต้ตัวชี้เต็มขอบถึงขอบ
  ไม่ใส่อะไร = กระดาษมุมมนของ Studio เหมือนเดิม (`menu::MenuLook::from_sheet`, `menu::draw_look`)
- ตัวอย่าง: `phai-os/crates/phai-display/src/desktop.css` (เมนูคลิกขวาของเดสก์ท็อป: เหลี่ยม แก้วฝ้าของแถบบน เส้นของแถบ)
- เมนูวาดใน `phai_surface::draw_over` (เหนือสิ่งที่โปรแกรมวาดเอง) ฟอร์มที่ไม่มี control เลยก็ได้ (`desktop.phf`: เมนูอย่างเดียว)

### การ์ดเรียงแถว (`list::View::Cards`) และการ์ดแก้วฝ้าจาก CSS ที่ไม่มีป่าไผ่ข้างหลัง (Alt+Tab ของ Phai Desktop 2026-12-09)

- List มุมมองใหม่ `l.view = View::Cards(กว้าง, สูง)`: การ์ดเรียงในแถวเดียว เลื่อนไปทางข้าง (พื้นที่สูงหนึ่งใบ)
  แต่ละใบคือรูปของแถว (`Row::picture` ย่อลงแต่คงสัดส่วน) หรือไม่มีรูป = การ์ดจางกับไอคอนใหญ่ (`Painter::app_icon`)
  ใต้การ์ดมีไอคอนเล็กกับคำ ใบที่เลือกมีวงสีเน้นรอบ ระยะห่างระหว่างการ์ด `list::CARD_GAP` (18)
  ใช้ `list::keep_chosen_in_view`, `hit`, `move_key` (← →) แบบเดียวกับมุมมองอื่น
- `Picture::shrunk(px, w, h, max_w, max_h)`: ย่อพิกเซลแบบของ phai-display (`0xAARRGGBB` premultiplied: buffer ของหน้าต่าง)
  ครั้งเดียว ให้เล็กไม่เกินที่กำหนด แต่ละจุดเฉลี่ยไม่เกิน 4x4 จุด ให้ภาพของการ์ดใช้ที่เท่าการ์ด ไม่ใช่เท่าหน้าต่าง
- panel class `card` ที่ CSS บอก `backdrop-filter: blur()` แต่หน้าต่างไม่มี grove ข้างหลัง (ฟอร์มที่วางบนภาพพื้นหลังของ Phai Desktop):
  วาดเป็นแก้วฝ้าของ painter (`Painter::frost`) มืดเท่า alpha ของ `background`, มี `box-shadow` = เงาใต้ (`Painter::shadow`),
  `border-color` = เส้นรอบ (เดิมวาดเป็นสีทึบ)
- ตัวอย่าง: `phai-os/crates/phai-display/src/switcher.phf` (การ์ดแก้วฝ้าของ `desktop.css` กับ list `cards`), `switcher.rs`
- (2026-12-09, Snap) การ์ดแก้วฝ้าแบบนี้วาดแก้วฝ้าก่อน แล้ว `background` ทับตาม alpha ของมัน (สีเขียวโปร่งของเป้าหมาย Snap ได้);
  ปุ่มที่ CSS ให้พื้นโปร่ง + `backdrop-filter: none` = แผ่นเรียบสีนั้น ไม่ใช่หยดน้ำ (`modern::css_button`) ใช้กับช่องของเมนู Snap
  (`button.ghost` ใน `desktop.css`, ฟอร์ม `snap.phf`: 11 ปุ่มวางตามช่องของแต่ละแบบ, `snap_target.phf`: `panel.card.success`)
- (2026-12-09, การตั้งค่าด่วน) สวิตช์ที่ทำจากตัวควบคุมที่มีอยู่ ไม่ต้องมีชนิดใหม่: ปุ่ม `choice` (`checked` = เปิด) เป็นพื้น
  วาง Picture (ไอคอน) กับ Label (ชื่อ, บรรทัดใต้) ทับ แล้วปุ่ม `flat sm` (ลูกศรไปหน้าต่อ) ไว้บนสุด การคลิกโดนปุ่มบนสุด
  - Picture: ไอคอนเป็นสี `color` ของ CSS ของโปรเจกต์ (รวม `:checked`, `:disabled`) ไม่บอก = สีเน้น (`dim` = สีจาง) ตามเดิม
  - ตัวควบคุมที่โปรแกรมปิด (`Live::off`) เป็น `:disabled` ของ CSS ทุกชนิด (สวิตช์ที่เครื่องไม่มี: จาง)
  - ปุ่มที่กว้างเท่าสูง (ปุ่มไอคอนกลม 36 x 36) ไม่ถูกทำให้เรียวเหลือ 30 (`modern::drop_rect`)
  - `Scaled` ส่ง `frost`, `shadow`, `icon_sized`, `app_icon`, `app_icon_lit`, `stand_in_for` ต่อให้ painter ข้างใน
    (การ์ดแก้วฝ้าที่วาดใหญ่ตามขนาดตัวอักษรของ Phai Desktop ได้แก้วฝ้าและเงาของ painter เอง ไม่ใช่ของแทน)
  - ตัวอย่าง: `phai-os/crates/phai-display/src/quick.phf` และ `quick.rs` (`live`: checked/off/hidden ตามเครื่อง)
- (2026-12-09, เมนูไผ่) เมนูที่ห้อยจากชื่อบนแถบเมนู (เมนูไผ่มุมซ้ายบนของ Phai Desktop เหมือนเมนู Apple):
  - แถวของ `[[menu]]` มี `class` ได้ (`{ id = "about", label = "เกี่ยวกับเครื่องนี้", glyph = "help", class = "tile tile-gray" }`):
    `tile tile-<สี>` = ไอคอนขาวบนแผ่นสีนั้น (สีของ `modern::TILES`: gray slate green pink red indigo blue orange ...)
    `colour` = ไอคอนสีของ Studio ชื่อนั้น (ชุดเดียวกับ ribbon: `merge-cells`, `group`, `bring-forward`...) แทนไอคอนเส้น `<ชื่อ>-16`; แถวที่ปิดอยู่ไอคอนจาง ชื่อที่ไม่มีไม่วาด (phai-office ขลุ่ยไผ่ 2026-12-10, `a_row_of_class_colour_draws_studio_s_colour_icon`)
    โค้ดที่สร้างเขียน `.class("...")` เฉพาะแถวที่มี และ `.off(true)` เฉพาะแถว `disabled` (ฟอร์มอื่นไม่เปลี่ยน)
  - แถวที่มีแต่ `label` ไม่มี `id` เป็นหัวข้อ (`{ label = "ตัวแบ่งส่วน" }` → `MenuItem::heading`; ฟอร์ม Windows: แถวเทาเลือกไม่ได้) และ `detail = "..."`
    เป็นบรรทัดที่สองใต้คำ จางและเล็กกว่า (`.detail(...)`, คำแปลที่ `menu.<label>.<id>.detail`) (2026-12-13, เอกสารไผ่: เมนูตัวแบ่งแบบ Word)
  - เมนูข้าง (`MenuItem::sub(items)`, โปรแกรมใส่: รายการล่าสุด): แถวนั้นมีลูกศร → ชี้แล้วเปิดเมนูข้างชิดขอบขวา (ไม่มีที่: ซ้าย)
    แถวแรกตรงกับแถวที่เปิด อยู่ในห้องเสมอ ชี้แถวอื่นหรือออกนอกทั้งสองปิด (`menu.point(area, x, y)` ทุกครั้งที่เมาส์ขยับ,
    `menu.rest` ถามให้ด้วย) คลิกแถวในเมนูข้างได้ `MenuHit::Item(id)` ของแถวนั้น; ไม่มีอะไรให้เลือก: ใส่เมนูอื่นของฟอร์ม
    ที่มีแถว `disabled` (เมนูไผ่: `recent_none` "ยังไม่ได้เปิดโปรแกรมใด")
  - `Menu::hanging(items, "start", ที่ของชื่อ, กว้าง, ห้อง)`: ห้อยใต้ชื่อไม่มีช่องว่าง เป็นแผ่นเดียวกับแท็บของชื่อ (แก้วฝ้า
    และเส้นขอบต่อกัน) `draw_over` วาดชื่อนั้นซ้ำบนแท็บ (แถบที่ `hidden` ไม่วาด: โปรแกรมวาดเอง) ห้อง = ทั้งจอ ไม่ใช่แค่แถบ
  - `Scaled` (วาดใหญ่ตามขนาดตัวอักษร) รู้จักไอคอนขนาดของมันเอง: `mark-18` ที่ 150 % ขอ `mark-27` (เดิมหายไป)
  - ตัวอย่าง: `phai-os/crates/phai-display/src/topbar.phf` (`[[menu]] label = "start"`) และ `phai_menu.rs`
    (เปิด, เมนูข้างของโปรแกรมล่าสุด, ชื่อคนที่ออกจากระบบ, วาดใหญ่ตามตัวอักษรด้วย `Scaled`)

### คนให้เลือก (`list::View::People`, หน้าเข้าสู่ระบบของ Phai Desktop 2026-12-09)

- List มุมมองใหม่ `l.view = View::People`: คนเรียงในแถวเดียวกลางที่ของ list แต่ละคนเป็นการ์ด 112 x 104 ห่างกัน 12
  (`list::PERSON_W`, `PERSON_H`, `PERSON_GAP`): รูปกลม 52 (รูปของแถว `Row::picture` หรือไอคอนของแถว ไม่มี = `user`)
  ชื่อใต้รูป ยาวไปตัดด้วย "…" (ไม่ใช่ตัวอักษรแรก: ร ตัวเดียวของฟอนต์ไทยไม่มีหัวอ่านเป็น s); คนที่เลือกอยู่บนการ์ดจางมีวงสีเน้น
  ชื่อตัวหนา มากกว่าที่แถวรับได้ไปอยู่แถวล่าง (list สูงแถวเดียว = เลื่อน: `list::keep_chosen_in_view`); `hit`, `move_key` (← →)
  แบบเดียวกับมุมมองอื่น
- ตัวอย่าง: `phai-os/crates/phai-display/src/login.phf` (ฟอร์มเต็มจอ ทุกอย่าง anchor ว่าง = อยู่กลางจอ, การ์ด `panel.card.glass`,
  ช่อง `password` กับ `name` ที่เดียวกันซ่อนสลับ, บรรทัดใต้ช่องสี่แบบซ่อนสลับ, list `people`) และ `login.rs`

### แถวของรูปภาพ (`MenuItem::cards`, สไตล์ตารางของปล้องไผ่; 2026-12-08) และเมนูที่เปิดขึ้นข้างบน (`Menu::above`)

- `MenuItem::cards(vec![MenuCard { id, words, picture, chosen }])` แถวของการ์ดรูป (โปรแกรมวาดรูปเอง `Picture`) คลิกการ์ดส่ง
  `Program::menu(id)` ชื่อการ์ดเป็นคำแนะนำ `chosen` = มีกรอบสีเน้น (สไตล์ที่ใช้อยู่) `menu.card_rects(แถว)` กรอบของการ์ดแต่ละใบ
  เมนูกว้างพอดีแถวการ์ด (`Menu::from_bar`)
- `menu.above = Some(บนของเซลล์)`: เมนูที่ไม่พอข้างล่าง ไปอยู่เหนือสิ่งที่เปิดมัน (ขอบล่างที่ `above - 2`) ไม่ทับเซลล์ (รายการของเซลล์ใกล้ขอบล่างหน้าต่าง)
- ribbon gallery มีรูปของโปรแกรมได้: `live.ribbons[id].pictures.insert("gallery_id", Vec<Picture>)` หนึ่งรูปต่อการ์ด (วาดกลางการ์ด ชื่อเป็นคำแนะนำ)
- แกลเลอรีไอคอน (แทรก > รูปร่าง ของ Word ในใบไผ่; 2026-12-09): `MenuItem::cards(..).class("icons x2")` class `icons` ไม่มีกระดาษขาว
  และขอบของแต่ละการ์ด รูปเป็นหน้ากาก (อ่านแต่ alpha) วาดด้วยสีตัวอักษรของธีม รูปเดียวใช้ได้ทุกธีม การ์ดใต้ตัวชี้สว่างแบบแถว;
  class `x2` รูปทำไว้สองเท่าของขนาดที่แสดง คมบนจอละเอียดถึงสองเท่า ทุกแถวการ์ด การ์ดใต้ตัวชี้ (แสงเกินครึ่ง) แสดงชื่อ (`words`) เป็นป้ายใต้การ์ด
  (เหนือการ์ดเมื่อชิดขอบล่างหน้าต่าง) ทดสอบ `menu::tests::a_gallery_of_icons_draws_masks_in_the_theme_s_colour_and_names_the_one_pointed_at`
- จานสี (สีแบบอักษรของ Word ในเอกสารไผ่; 2026-12-12): `MenuItem::cards(..).class("swatches")` แต่ละใบเป็น `Card::swatch(id, ชื่อ, rgb, เลือกอยู่)`
  วาดเป็นสี่เหลี่ยมสีมุมมน 18 px สีอ่อน (ขาว เทาอ่อน) มีขอบให้เห็นบนกระดาษ ใบที่ชี้มีวงสีตัวอักษร ใบที่เลือกอยู่มีวงสีเน้น ชื่อขึ้นเป็นคำแนะนำ
  แถว `swatches tints` ชิดกัน (ระดับอ่อน-เข้มของสีหนึ่งเป็นคอลัมน์ของสีนั้น) หัวข้อ `MenuItem::heading` คั่นกลุ่ม (สีของธีม สีมาตรฐาน)

### แถวที่เลือกแล้วเมนูไม่ปิด (`MenuItem::stays`, ติ๊กค่าในตัวกรองของปล้องไผ่; 2026-12-08)

- `MenuItem::new("v:3", "ก").icon("ok").stays()` คลิกหรือ Enter ที่แถวนี้ เมนูยังเปิดอยู่ (`MenuHit::Part`) โปรแกรมได้ `Program::menu("v:3")`
  และแก้แถวของเมนูที่เปิดอยู่ได้ (`live.menu.items[i].icon`) เหมือนติ๊กค่าในรายการตัวกรองของ Excel; แถวอื่น (ตกลง) ปิดเมนูเหมือนเดิม
- ทดสอบ `menu::tests::a_row_that_stays_keeps_the_menu_open` และใน phai-app (คลิก Enter)

### เมนูที่มีตารางสี่เหลี่ยมให้เลือกขนาด (`MenuItem::grid`, แทรกตารางของ Word; ใบไผ่ 2026-12-08)

- `MenuItem::grid("table_grid", "แทรกตาราง", 10, 8).sample("ตาราง")` เป็นแถวของเมนู (`live.menu`) ที่มีคำอยู่บนสี่เหลี่ยม 10 x 8 ช่อง
  (ห่างกัน 22 px) เมื่อเมาส์ผ่านช่องคำเปลี่ยนเป็น `ตาราง 3x2` (ไม่มี `sample` ก็เป็น `3x2`) และช่องจากมุมบนซ้ายถึงเมาส์สว่างขึ้น;
  คลิกช่องส่ง `Program::menu("table_grid:3x2")` (`<id>:<คอลัมน์>x<แถว>`); เมนูกว้างพอดีกับช่อง (`Menu::from_bar`)
- ช่องที่เมาส์อยู่หาตอน phai-app ถามสปริงที่จะให้สว่าง (`Menu::hover_key` ทุกเฟรม) เก็บใน `Menu::grid_at` (`Cell`, เมนูยังส่ง `&Menu`);
  ปุ่มลูกศร/Enter ข้ามแถวนี้ไป (ให้มีแถวอีกแถวที่เปิดหน้าต่างพิมพ์ตัวเลข: `แทรกตาราง…`)
- ทดสอบ `menu::tests::a_grid_row_chooses_a_size_by_the_square_under_the_pointer`

### หน้า HTML ของโปรแกรมเอง (`phai_surface::page`, `Theme::page_css`; phai-browser 2026-12-10)

หน้าที่โปรแกรมแสดงเป็น HTML (แท็บใหม่ การตั้งค่า ประวัติ หน้าแจ้งเตือนของเบราว์เซอร์) เป็น **ไฟล์ของโปรเจกต์**
(เช่น `pages/newtab.html` กับ `pages/pages.css`) ที่เปิดแก้ใน Studio ได้ โค้ดของโปรแกรมให้แค่ข้อมูล ไม่เขียน markup
ตำแหน่ง ขนาด หรือสีของหน้าเอง

- ในไฟล์หน้า: `{name}` คือค่าชื่อนั้น (ข้อความถูก escape; หรือ `Html` ที่ page สร้าง), `<template data-each="rows">...</template>`
  ซ้ำตามแถว (แต่ละแถวเห็นค่าของตัวเองก่อน แล้วค่าของหน้า), `<template data-if="x">` / `data-unless` แสดงเมื่อมีค่า
  (ไม่ว่าง ไม่ใช่ "0") / ไม่มี ซ้อนกันได้ ชื่อคือตัวอักษรหรือ `_` ตามด้วยตัวอักษร ตัวเลข `_` จึงไม่ไปแตะ CSS (`a{color:red}`)
  และสคริปต์ (`if (a) { b(); }`) ชื่อที่ไม่มีค่าถูกปล่อยไว้ตามเดิม
- ในโค้ด: `page::fill(include_str!("../pages/x.html"), &Values::new().text("title", ..).list("rows", ..).flag("none", ..))`
- `page::problems(t)` บอก template ที่ไม่ปิดหรือชนิดที่ไม่รู้จัก, `page::wanted(t)` ชื่อที่หน้าขอ: ใช้ในเทสต์ของโปรเจกต์
- สี: `Theme::page_css()` ให้ตัวแปรมาตรฐานของธีมหน้าต่าง (`--canvas --surface --raised --text --muted --accent
  --accent-hover --accent-tint --on-accent --border --hover --elevation-1 --elevation-2`, `color-scheme`) ใส่ใน `<style>` ของหน้า
  CSS ของหน้าใช้แค่ชื่อเหล่านี้ หน้าจึงเปลี่ยนตามธีมที่เลือก (สว่าง มืด มรกต) โดยไม่มีสีของตัวเอง
- ค่าที่ใส่ไม่ถูกอ่านซ้ำ (ค่าที่มี `{x}` หรือ `<template` เป็นแค่ข้อความ) และเติมทีละรอบต่อชั้นที่ซ้อน 20,000 แถวไม่ถึง 2 วินาที

### ฟอร์มของ Phai OS เป็นหน้าเว็บธรรมดา (`phai_surface::html`; หน้าแอดมินของ Phai Server 2026-12-13)

ฟอร์มเดียวกับที่วาดบนจอ (`platform = "phai"`) กับ Live ของมัน เขียนเป็น HTML ธรรมดาให้เซิร์ฟเวอร์ตอบ ไม่มี JavaScript
เปิดได้บนมือถือเก่า: `html::page_with_icons(&FORM, &live, action, hidden, icon)` แล้ว `html::post(&FORM, &mut live, body)`
อ่าน POST กลับเข้า Live และบอกปุ่มที่กด (ปุ่มหรือช่องที่ซ่อนหรือปิดอยู่ เปลี่ยนหรือกดด้วย request ปลอมไม่ได้)

- เรียงตามที่คนอ่าน (บนลงล่าง ซ้ายไปขวา) ซ่อนแล้วไม่อยู่ในหน้า ทุกคำ escape ปุ่มส่ง `button=<id>`
- `label` class `heading` เป็น `<h1>`, `section` เป็น `<h2>` นอกนั้น `<p>`; `image` ของ label วาดเป็นไอคอนหน้าคำ
  (ข้อความเตือน ข้อความสำเร็จ) บนจอวาดไอคอน 16 px แล้วเลื่อนคำไปทางขวา; label กับ image เปิดให้ใช้ในฟอร์ม Phai แล้ว
- `edit` บอกแป้นพิมพ์ของมือถือตาม class: `password` (autocomplete current-password; กับ `new-password` เป็นรหัสใหม่),
  `numeric` (แป้นตัวเลข เช่น PIN; กับ `one-time-code` เป็นรหัสลงชื่อไม่กี่หลัก ให้มือถือเสนอรหัสจากข้อความหรือที่เก็บรหัสผ่าน), `username` และ `latin` (ไม่ขึ้นตัวใหญ่เอง ไม่ตรวจคำ) ทั้งหมดอยู่ในรายชื่อ class มาตรฐาน
- `list` เป็นปุ่มเลือก (radio `name=<id> value=<row id>`); list ที่อยู่ใน `live.off` เป็นแค่แถวให้อ่าน ไม่มีปุ่มเลือก
- `combo` ส่งลำดับของตัวเลือก, `checkbox` ส่ง `on`
- `list` ที่อยู่ใน `live.off` และแถวมี `cells` เป็นตาราง `<table>`: คำของแถวเป็นหัวแถว (`<th>` กับไอคอน `icon` ของแถว)
  แต่ละ cell เป็นคอลัมน์ `List::columns` เป็นแถวหัว (ข้อมูลเครื่องในหน้าสถานะ) ไอคอนของแถวขึ้นใน list ทุกแบบ
- `picture` เป็น `<img>` จากที่อยู่ที่โปรแกรมให้ (`live.set_text(id, "/phai/qr.svg")`) ขนาดตามฟอร์ม คำของฟอร์มเป็น `alt`;
  ไม่มีที่อยู่ก็เป็นไอคอนของไผ่ชื่อ `image`; ไม่มีทั้งสองก็ไม่เขียนอะไร
- หน้าที่ใช้อยู่: phai-os `crates/phai-admin` ทุกหน้า (`login`, `recover`, `people`, `confirm`, `shares`, `backup`, `power`,
  `install`, `progress` เป็น `.phf`) หน้าตาเป็น CSS ของโปรเจกต์ (`.phai-form`, `.phai-label.success` ...)

- `list` ที่อยู่ใน `live.off` มี `List::columns` แต่ยังไม่มีแถว: เป็นตารางที่มีแถวหัว และแถวเดียวบอกว่ายังไม่มี (คำของ list หรือ `—`)

## เว็บฟอร์มไผ่ — `platform = "phs"` (phs_blueprint พ3, 2026-12-13)

ฟอร์มที่ `[form]` มี `platform = "phs"` เป็นหน้าหนึ่งของเว็บภาษาไผ่ (PHS) ทำบนเซิร์ฟเวอร์เป็น HTML ธรรมดา Studio ออกแบบ
เหมือนฟอร์มของ Phai OS ทุกอย่าง (ชนิด class properties ชุดเดียวกัน) ฟอร์มอยู่ใน `pages/` ของเว็บ ข้างมันมี:

- `x_ui.rs` Studio เขียนทุกครั้งที่บันทึก **ห้ามแก้ด้วยมือ**: `FORM` (`phs_form::Form`), `trait XEvents` (`load` และ method
  ของแต่ละปุ่ม `fn save_click(&mut self, ui: &mut phs_form::Ui, db: &Db, sender: &Control) -> phs::Result<()>`), และ `Page`,
  `load`, `post_form` ของหน้า ไม่มี `use` และ `#!` เพราะ `x.rs` เอาไปใส่ใน module ของมันด้วย `include!("x_ui.rs");`
  (phs-compile นับ `Page` `load` `post_form` ในไฟล์ที่ include ด้วย และไม่ถือ `x_ui.rs` ที่มี `x.phf` ข้าง ๆ เป็นหน้า)
- `x.phs` Studio เขียนทุกครั้ง **ห้ามแก้ด้วยมือ**: `<?raw form ?>` ใน layout `main` ของเว็บ (`title` เป็นของฟอร์ม) หรือเป็นหน้า HTML
  ทั้งหน้าเมื่อเว็บไม่มี layout
- `x.rs` Studio เขียนครั้งเดียว เป็นของคน: `struct X` (`Default`) และ `impl XEvents for X`
- ชนิดที่ไปเว็บได้: label button edit textarea checkbox combo list listbox grid slider progress picture chart (รูป SVG ในหน้า
  ข้อมูลเป็นของโปรแกรม: `ui.set_chart`); panel และ group ไม่ขึ้นเป็นกรอบ (ของข้างในขึ้น) ชนิดอื่น (timer, tabs...) อ่านฟอร์มไม่ผ่าน
  และบอกว่าตัวไหน ไม่หายเงียบ
- `grid` เป็นตาราง HTML; มี `bind` (`table`, `columns`, `keys`) อ่านจากฐานข้อมูลของเว็บหลัง `load` ทีละ `phs_form::PER_PAGE` (20)
  แถว เรียงตาม `keys` มี ‹ ก่อนหน้า กับ ถัดไป › ใต้ตาราง หัวคอลัมน์เป็น `columns` ของ grid; ไม่ผูกก็ใส่เองด้วย `ui.table(...)`
- ทำงานอย่างไร (phai-phs `crates/phs-form`): GET ทำฟอร์ม เรียก `load` อ่านตารางที่ผูก แล้วใส่สิ่งที่คนพิมพ์ไว้คืน; กดปุ่มส่ง POST
  ไป `?form` พร้อม token CSRF ทำฟอร์มใหม่ อ่านค่าที่พิมพ์ เรียก method ของปุ่ม (กดได้เฉพาะปุ่มที่แสดงและใช้ได้) เก็บสภาพฟอร์มไว้ใน
  session หนึ่งครั้ง แล้ว 303 กลับหน้าเดิมพร้อม query เดิม (รีเฟรชไม่ส่งซ้ำ ปุ่ม Back ใช้ได้); รหัสผ่านไม่ถูกเก็บ
- `Ui`: `text` `set_text` `checked` `set_checked` `chosen` `chosen_text` `choose` `set_items` `show` `visible` `enable`
  `enabled` `value` `set_value` `keep` `kept` (ค่าที่ซ่อนในหน้า คนเห็นและแก้ได้: ห้ามเป็นความลับหรือสิทธิ์) `go` (หลังปุ่มไปหน้าอื่น)
  `table` `bind_table` `set_headings` `allow` `allowed` `is_post_back` `set_chart` `chart_mut` `set_tooltip` (คำว่าง: เอาออก;
  เป็น `title=` ของตัวนั้น) `tooltip`; อ่าน request: `header(name)` (ชื่อตัวเล็กใหญ่ก็ได้; ไม่ให้ `Cookie`; ค่าเกิน 8 KB อ่านได้ None
  ไม่ตัดครึ่ง) `query(name)` ทั้งสองอ่านได้ทั้งใน `load` และ method ของปุ่ม ไม่ถูกเก็บใน session และไม่เขียนลงหน้า กราฟและ ToolTip ที่
  `load` ใส่ใส่ใหม่ทุกครั้ง ที่ method ของปุ่มใส่ ตามไปถึงหน้าหลัง 303 (phs-form 2026-12-17)
- grid ที่ผูกและมี `keys` แก้ เพิ่ม ลบแถวบนหน้าได้ตาม `read_only` (ReadOnly), `allow_add_rows`, `allow_delete_rows` เหมือนบน
  Windows: Studio เขียน `ui.allow(id, phs_form::Edits { change, add, delete })` ก่อน `load` และ `load` ลดได้ (เช่นคนที่ยังไม่เข้าระบบ:
  `ui.allow("grid", phs_form::Edits::NONE)`) **หน้าเว็บทุกคนเปิดได้: grid ที่คนทั่วไปไม่ควรแก้ ตั้ง ReadOnly และปิด AllowAdd/
  AllowDelete หรือลดใน `load`** แต่ละแถวมี แก้ไข และ ลบ (ถามก่อน) ใต้ตารางมี เพิ่มแถว (ช่องที่ว่างให้ฐานข้อมูลใส่เอง เช่นรหัส)
  บันทึกหรือลบได้เฉพาะเมื่อแถวยังเป็นอย่างที่เปิด (รุ่นของแถว): ใครแก้ก่อน หน้าบอก "มีคนแก้แถวนี้ก่อน" และเปิดค่าใหม่ให้ ไม่เขียนทับ;
  ฐานข้อมูลไม่รับ (รหัสซ้ำ ชนิดผิด) หน้าบอกคำของมัน ช่องที่พิมพ์ยังอยู่; ช่องว่างที่เดิมเป็น NULL ยังเป็น NULL
- กดครั้งเดียวได้ผลครั้งเดียว: ทุกหน้าที่แสดงมี `_press` ที่ session ของคนนั้นรับได้ครั้งเดียว (เปิดค้างได้ `phs_form::PRESSES` = 16
  หน้า) หน้าเดิมส่งซ้ำ (กดรัว Back แล้วส่ง) ได้แค่หน้าเดิม ไม่มีอะไรทำซ้ำ
- หน้าตา: Studio เขียน `public/phai-form.css` ทุกครั้งที่บันทึกฟอร์ม จาก `theme.css` ของเว็บ (ไม่มีก็ phai:light) แบบเดียวกับ
  Web App แล้ว `web.css` ทับ (**ห้ามแก้ phai-form.css ด้วยมือ**) ใต้ธีมคือที่วางของแต่ละ control ที่ใช้แค่ตัวแปรมาตรฐาน
  (`--surface` `--text` `--accent` `--border` `--radius-m`...) ธีมไหนก็ใส่ได้ หน้าของฟอร์มลิงก์ `/phai-form.css` เอง
- New Project > เว็บฟอร์มไผ่ (`phs new --form`): เว็บที่มี phs-db กับ phs-form หน้าแรกเป็นฟอร์มชื่อ ปุ่มทักทาย และตารางผู้มาเยือน

## ยังไม่อยู่ในรุ่น 1

control ที่ผู้ใช้ทำเอง, รูปภาพ, ฟอร์มซ้อนฟอร์ม, data binding — เพิ่มเป็น `format = 2` เมื่อจำเป็น
designer อ่านรุ่นเก่าได้เสมอ
