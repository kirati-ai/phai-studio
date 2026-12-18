# ข้อเสนอ: โปรแกรมฟอร์ม Windows ของ Phai Studio ไปรันบน Linux

ร่างให้เจ้านายแก้ (2026-12-08) · คำถามของเจ้านาย: "phai-ui ไปหาวิธีมานำเสนอว่า จะทำยังไง ให้มันได้"

## 1. วันนี้อยู่ตรงไหน

- **Studio เลือก Platform ได้แล้ว** (เมนู Build: Windows / Linux (x86-64) / Linux (ARM64), จำค่าไว้, แถบสถานะบอก
  เช่น "Release · Linux (x86-64)"). Studio ส่ง `--target` ให้ cargo และใช้ linker ของ Rust เอง (`rust-lld`)
  เมื่อโปรเจกต์ไม่ได้ตั้ง linker ไว้เอง ไม่ต้องลง C toolchain. ถ้าเครื่องยังไม่มีไลบรารีของ Linux, Studio ถามแล้ว
  `rustup target add` ให้ (ราว 40 MB).
- **ฟอร์มของ Phai OS (Platform = phai) build ให้ Linux ได้แล้ว**: phai-calc ของ phai-os build ด้วยคำสั่งเดียวกับที่
  Studio ส่ง ได้ ELF แบบ static ทั้งสองแบบ (2026-12-08, release):
  x86-64 2,364,944 ไบต์ (56.6 วินาที), ARM64 2,040,808 ไบต์ (70.7 วินาที).
- **ฟอร์มของ Windows ยัง build ให้ Linux ไม่ได้**: phai-ui วาดด้วย Win32 (38 ไฟล์, 26,661 บรรทัด) และ `_ui.rs` ที่
  Studio เขียนเรียก Win32 ตรง (`CreateWindowExW`, `HWND`, `wm::`). Studio ตอนนี้บอกก่อน build ว่า "โปรเจกต์นี้ใช้
  phai-ui ... ยัง build ให้ Linux ไม่ได้" แทนที่จะปล่อยให้ cargo ล้มด้วย error ยาว ๆ.
- ข่าวดี: **โค้ดของคนเขียนโปรแกรม (`<form>.rs`) แทบไม่แตะ Win32** - ใช้ `phai_ui::prelude` และ
  `ui.<id>.method()` เกือบทั้งหมด. ส่วนที่ผูกกับ Windows คือ phai-ui และ `_ui.rs` ที่ Studio เขียน ซึ่งเป็นของ Studio เอง.

## 2. ทางที่เสนอ: ทำแบบที่ phai-web ทำสำเร็จแล้ว

Studio เคยพาฟอร์ม Windows ไปที่อื่นมาแล้วหนึ่งครั้ง คือเว็บ (PWA): phai-web (4,873 บรรทัด) มีชื่อเหมือน phai-ui ทุกตัว
(`HWND`, ชนิด control, prelude), phai-form เขียน `_ui.rs` ชุดที่สอง (`web/<form>_ui.rs`), และโปรเจกต์สลับด้วยสองบรรทัด:

```rust
#[cfg(target_arch = "wasm32")]
extern crate phai_web as phai_ui;
#[cfg_attr(target_arch = "wasm32", path = "web/main_window_ui.rs")]
mod main_window_ui;
```

**เสนอให้ทำ Linux แบบเดียวกัน:**

1. **crate ใหม่ใน Studio: `phai-ui-os`** (ชื่อให้เจ้านายแก้) มีชื่อสาธารณะเหมือน phai-ui ทุกตัวที่ `<form>.rs` ใช้
   (prelude, ชนิด control และ method ของมัน, `message_box`, event) - properties และ methods เหมือนกันทุกที่
   (กฎข้อ 6 "css ต่างกัน แต่ properties และ method ไม่ต่างกัน").
2. **ข้างใน วาดด้วย phai-surface** (ของ Studio อยู่แล้ว: 12 ชนิด, panel classes, `trait Painter`, `Form`/`Live`)
   - control แต่ละตัวของ phai-ui ชี้ไปที่ชนิดของ phai-surface ที่ตรงกัน, ตัวไหนยังไม่มี ทำเพิ่มใน phai-surface
   (โตจากตัวที่มี ไม่ทำตัวหน้าตาเหมือนกันขึ้นมาใหม่).
3. **หน้าต่างและ event ใช้ phai-app** (ของ phai-os, 4,268 บรรทัด): บน Linux เป็น Wayland client, บน Windows มี
   win.rs ของมันเอง - **ทดสอบบน Windows เครื่องนี้ได้ก่อนส่งไป Linux** (ใบไผ่ก็รันผ่านทางนี้อยู่แล้ว).
4. **phai-form เขียน `_ui.rs` ชุดที่สาม: `os/<form>_ui.rs`** - Studio เขียนให้เหมือนชุดเว็บ, คนไม่ต้องแก้เอง.
5. **โปรเจกต์สลับด้วย cfg** (Studio ใส่ให้เมื่อเลือก Linux ครั้งแรก):
   ```rust
   #[cfg(target_os = "linux")]
   extern crate phai_ui_os as phai_ui;
   #[cfg_attr(target_os = "linux", path = "os/main_window_ui.rs")]
   mod main_window_ui;
   ```
   ```toml
   [target.'cfg(windows)'.dependencies]
   phai-ui = { ... }
   [target.'cfg(target_os = "linux")'.dependencies]
   phai-ui-os = { ... }
   ```
6. **`<form>.rs` ไม่ต้องแก้สักบรรทัด** - โปรแกรมเดียว build ได้ทั้ง Windows (หน้าตา Windows) และ Linux
   (หน้าตาแก้วหยดน้ำของ Phai OS ตาม theme CSS).

## ล1 ทำแล้ว (2026-12-08, เจ้านาย: "เริ่ม ล1 เลย")

- **crates/phai-ui-os** (Phai License 1.1): `form` (หน้าต่าง, control, event, timer, message box), `ctl` (Label, Button, TextBox,
  CheckBox, RadioButton, ComboBox, ListBox, CheckedListBox, ProgressBar, TrackBar, StatusBar, PictureBox, Panel, GroupBox,
  Timer พร้อม method ชื่อเดียวกับ phai-ui), `app` (เวลาท้องถิ่นจากไฟล์โซนเวลา `/etc/localtime`, เปิดไฟล์ด้วย xdg-open),
  `events.rs` ของ phai-web และ `text.rs` / `convert.rs` ของ phai-ui ใช้ไฟล์เดียวกัน (ไม่คัดลอก); `host` ทำ
  `phai_surface::Form` จาก control แล้วให้ phai-app รัน (dock: status bar ล่าง, fill ตรงกลาง)
- **phai-form `os`**: เขียน `src/os/<form>_ui.rs` ด้วยตัวเขียนของเว็บ (`web::generate_for(f, true)`) - เว้นสิ่งที่ยังไม่มี
  (`os::left_out`: grid, tree, split, chart, toolbar)
- **Studio**: Build > Platform: Linux กับโปรเจกต์ฟอร์ม Windows → เขียน `src/os/` ใหม่ทุกครั้ง, Cargo.toml (phai-ui ไป
  `cfg(windows)`, phai-ui-os ที่ `cfg(target_os = "linux")`) และ main.rs (`extern crate phai_ui_os as phai_ui;`, path ของ
  `_ui`) ครั้งเดียว, บอกใน Output ว่าอะไรยังไม่มีบน Linux; คำสั่ง `phai-studio linux <โฟลเดอร์>` ทำแบบเดียวกัน;
  `gen` เขียน `os/` ให้ด้วยเมื่อโปรเจกต์มีโฟลเดอร์นั้น
- **หลักฐาน**: โปรเจกต์ทดสอบ (สั่งกาแฟ: ชื่อ, combo, list, radio, checkbox, progress, timer, status bar, ไทยทั้งฟอร์ม)
  build เป็น Linux x86-64 ได้ ELF static 2,257,776 ไบต์ ใน 43 วินาที ไม่มี warning และ build เป็น Windows (phai-ui) จาก
  โค้ดเดียวกันได้ 538,624 ไบต์; เทสต์ `phai-ui-os/tests/coffee.rs` กดและพิมพ์ผ่าน `Program` ของ phai-app ครบทุกขั้น
  (ไม่มีชื่อ → กล่องข้อความ, radio กลุ่มเดียว, ปุ่มปิดระหว่างชง, timer 10 ครั้งไม่เร็วกว่า 900 ms, ล้าง) และวาดภาพแต่ละขั้น
- **ล2 ที่ทำแล้ว** (2026-12-16/17, commit 37d7151, a60ede9, 69ea8e5, e80d6a4, 9d7fb10, 9356865, 6e20408 และ toolbar; โปรแกรมทดสอบ `phai-ui-os/tests/ledger`):
  1. **TabControl**: แท็บ class `pages` ของ phai-surface (แท็บกว้างตามคำ กรอบหน้าข้างใต้), control บนแต่ละหน้าซ่อน/แสดงตาม
     หน้า (Visible ของโปรแกรมแยกจากของหน้า), `ctl::TabControl::selected_index`/`select_tab`; event ที่โค้ดของโปรแกรมยกขึ้น
     ระหว่าง method ของมันเองรันต่อหลัง method นั้น (เดิมไม่รันเลย)
  2. **เมนู**: แถบเมนูของฟอร์ม (panel class `menubar` บนสุด, `menu::BAR_H`; เมนูซ้อน ติ๊ก สีเทา ปุ่มลัด) และ context menu
     (ปุ่มขวา, Opening ก่อนเปิด; `phai_ui::menu`/`popup` ชุดเดียวกับเว็บ)
  3. **กล่องที่รอคำตอบ**: `form::run` ให้หน้าต่างอยู่ thread ของมันเอง โค้ดโปรแกรมอยู่ thread เดิม (`os::run_with`; ส่ง
     `Live` ไปมาทาง channel ไม่มีวงซ้อนในวงของหน้าต่าง) - `message_box` YesNo/OkCancel... และ `input_box` รอคำตอบได้จริง;
     ปิดหน้าต่างระหว่างรอ: โค้ดได้ "ไม่มีคำตอบ" แล้วไปต่อ
  4. **เปิด/บันทึกไฟล์ เลือกโฟลเดอร์**: `components::OpenFileDialog`/`SaveFileDialog`/`FolderBrowserDialog` (ชนิดและ
     method เดียวกับ Windows) ในหน้าต่างของไผ่เอง (`folders::Folders::for_files` ของ phai-surface อ่านดิสก์ด้วย std);
     ไฟล์ไม่มีบอกแล้วถามใหม่, บันทึกทับถามก่อน, ไม่มีนามสกุลใส่ DefaultExt หรือของชนิดที่เลือก; ยังไม่มี FileOk และเลือก
     หลายไฟล์ (ได้ทีละไฟล์)
  5. **Grid (DataGridView)**: `ctl::Grid` ครบ 38 method เท่า Windows (`os/grid.rs`; ชนิดคอลัมน์ `Column`, `Align`, `Editor`,
     `format_value` ยกจาก `grid.rs` ไป `gridcol.rs` ใช้ร่วมกันสองระบบ) วาดด้วย List แบบ Details ของ phai-surface: หัวคอลัมน์
     (คลิกเรียง ขึ้นแล้วลง, ลากขอบขยาย), วาดเฉพาะแถวที่เห็น (แสนแถววาดเท่าสามแถว), รูปแบบคอลัมน์ (n2, ชิดขวา, ซ่อน), find,
     กรองตามคอลัมน์, master-detail, หน้าของตัวเอง (PageSize), copy_rows, CSV, xlsx; ดับเบิลคลิกเซลล์เปิดกล่องแก้คำ (OK เก็บและ
     on_change รัน, Escape ไม่เปลี่ยน; grid หรือคอลัมน์ read only ไม่เปิด); เลือกแถว = SelectionChanged (`select`)
  6. **TreeView**: `ctl::TreeView` และ `ctl::Node` method เท่า Windows (`os/tree.rs`) วาดด้วย List แบบ Details ไม่มีคอลัมน์ (ไม่มี
     หัว: `list::head_h`) แถวเยื้องตามชั้น ▸/▾ คลิกหรือดับเบิลคลิกเปิดปิด, เลือก = AfterSelect (`on_select`) ทั้งจากคนและจาก
     `select` ของโค้ด, select เปิดกิ่งเหนือมันและเลื่อนให้เห็น, ปิดกิ่งเหนืออันที่เลือกแล้วเลือกกิ่งนั้นแทน, remove เอากิ่งใต้มันไปด้วย;
     เพิ่มทีละกิ่งเป็นหมื่นทำแถวครั้งเดียวตอนหน้าต่างรับไป (20,500 กิ่ง 36 ms), ลึก 500 ชั้นเดินไม่ใช้ recursion
  7. **SplitContainer**: แผง class `split` ของ phai-surface (`split.rs`, `Live::splits`) สองช่องกับแถบที่ลากได้ (ลูกศรขยายเมื่อชี้,
     แต่ละช่องเหลืออย่างน้อย 25), control ในช่องยึด anchor กับช่องของมัน (Studio เขียน `form::set_split` บอกว่าตัวไหนอยู่ช่องไหน
     ด้วย `codegen::split_panes` ตัวเดียวกับ Windows), ปล่อยแถบแล้ว SplitterMoved (`on_change`); `ctl::SplitContainer`
     `splitter_distance`, `is_vertical` และ method ใหม่ทั้งสองระบบ `panel1_collapsed`/`panel2_collapsed` (ช่องหนึ่งพับ อีกช่องเต็ม
     ไม่มีแถบ; Windows: `split::set_collapsed`, `panes_now`)
  8. **Toolbar**: แถวปุ่มแบน (`flat tool`) ใต้แถบเมนู สูง 34 ทับบนพื้นที่ control เหมือน toolbar ที่ dock บนของ Windows; แต่ละปุ่มเป็น
     ไอคอนสีของไผ่ที่ตรงกับ glyph (`menu::icon_of`: OPEN → file-open, SAVE → save, PRINT → print...) หรือเป็นคำเมื่อไผ่ไม่มีไอคอนแบบนั้น;
     ปุ่มที่ค้างได้ค้างและเทาไปพร้อมรายการเมนู id เดียวกัน (`set_item_checked`, `set_item_enabled`) ปุ่มแบนที่ค้างมีพื้นสว่าง;
     ค่า glyph ย้ายจาก `icon.rs` (Windows) มา `phai_ui::glyph` ใช้ได้ทุกระบบ (`icon::glyph` ยังเป็นชื่อเดิม)
  9. **สิ่งที่หน้าต่างของสตูดิโอฐานข้อมูลไผ่ใช้** (2026-12-17; หน้าต่างหลักของมันเปิดบน Linux จากซอร์สเดียวกัน): ListView
     (grid ที่แก้ไม่ได้, `items_*`), WebBrowser (ยังไม่มี engine: บอกเป็นคำ, จำ url), ColorDialog (พิมพ์สีแบบ CSS), CheckedListBox ติ๊ก,
     NumericUpDown ค่า/ขอบเขต, TextBox `select`/`selection_*`/`selected_text`/`paste_text` (ตำแหน่ง UTF-16 เท่า Windows),
     `invoke` (`Invoker` ส่งงานจาก thread อื่นให้รันบน thread ของโปรแกรมทีละ tick สูงสุด 256 งาน, หน้าต่างปิดแล้วไม่รับ),
     `title`/`set_title`/`set_item_text`/`relabel` ที่ Studio เขียนใน Ui, `props::copy_headers`, `win::show(ui.toolbar)` ซ่อนปุ่มของ
     toolbar, toolbar กินที่บนก่อน control ที่ dock และ split ที่ dock ใต้มันพา control ในช่องไปด้วย
  10. **หน้าต่างที่สอง** (2026-12-17): แต่ละหน้าต่างมี control และ `Live` ของมันเอง (`World::lives` ตาม handle ของหน้าต่าง;
     `with_live` ทำกับหน้าต่างของ control ที่เรียกล่าสุด) id เดียวกันในสองหน้าต่างเป็นคนละตัว; `form::show` เปิดหน้าต่างของมันเอง
     (thread ของมันเอง, phai-app: Wayland หรือหน้าต่างของ Windows ที่ owner คือหน้าต่างเจ้าของ อยู่กลางเจ้าของ) แล้วไปต่อทันที,
     `form::show_dialog` รอคำตอบแบบ message_box (thread ของโปรแกรมรับคำจากทุกหน้าต่างทาง channel เดียว, ไม่มีวงซ้อนในวงของ
     หน้าต่าง) หน้าต่างอื่นไม่รับคลิก/ปุ่ม (`Program::inert`) แต่ยังวาด; method ของ dialog แก้ control ของหน้าต่างเจ้าของได้
     (หน้าต่างที่รออยู่ให้ยืม `Live` แล้วได้คืนเมื่อ method จบ); ปุ่มที่มี DialogResult ปิดหน้าต่างด้วยคำตอบนั้น, Enter/Escape
     คือ AcceptButton/CancelButton; หน้าต่างปิดแล้วคืนทุกอย่าง (ช่องของ control ใช้ซ้ำ, handler, timer, เมนู, grid, tree; ฟอร์มที่
     วาดเหมือนเดิมใช้ตัวเดิม) เปิดปิดกี่ครั้งก็ไม่โต; Studio เขียน `show`/`show_dialog`/`show_dialog_for` ด้วย `make_host`;
     `PHAI_PICTURE_MENU=id` เลือกเมนูก่อนวาดภาพ (`PHAI_PICTURE_CLICK=id` คลิก control เช่นปุ่มที่เปิดหน้าต่าง) หน้าต่างที่มันเปิดได้ภาพ `<out>-<Form>.png`. ledger มีหน้าต่างที่สอง
     `entry_dialog.phf` (เพิ่มรายการ...)
- **ฟอร์มในแผงของหน้าต่างอื่น (user control, `create_in`) บน Linux** (2026-12-17): ฟอร์มที่ `user_control = true` ได้ `create_in(parent, id,
  events)` `with(h, f)` `notify_parent()` เหมือน Windows; `form::set_next_parent` + `form::window` ทำฟอร์มที่ถูกถือ (`window_in`, ชนิด `inner`)
  control ของมันเป็นของมันเอง id อยู่ใต้ชื่อของมัน (`pane/text`; ซ้อนสองชั้น `pane/box/text`; ใส่ซ้ำในแผงเดียว `pane#2/`) จึงไม่ปนกับ id
  เดียวกันของหน้าต่างหรือฟอร์มที่ถูกถืออื่น; วาดในหน้าต่างที่ถือ: phai-surface `Live::insides` (`Inside`) วางตามขอบที่ยึดจากขนาดที่ออกแบบไว้
  ยืดตามแผง ตัดที่ขอบแผง ซ่อนเมื่อแผงหรือฟอร์มซ่อน แผงไม่มีที่ก็ไม่วาด Tab ข้าม; event (คลิก timer กล่องข้อความ) มาในหน้าต่างนั้น;
  ใส่หลังหน้าต่างแสดงแล้ว: ฟอร์มของหน้าต่างทำใหม่ครั้งเดียวหลัง method (`Did::form`); `close()` เอาออก คืนช่อง control, handler, timer
  ของมัน และสิ่งที่มันแสดง (`Live::forget`) ใส่ใหม่ไม่โต; หน้าต่างปิด ของที่ฟอร์มถือเก็บไว้ก็คืน. ยังไม่ได้: control ชนิด UserControl
  ในฟอร์มแม่บน Linux (writer ยังข้าม) และการเอา control ออกทีละตัว (ไม่มีทั้งสองระบบ)
- **ยังไม่ได้** (ล2 ที่เหลือ): หน้าต่างที่สองบน Phai Desktop ยังไม่ผูกกับเจ้าของ (xdg_toplevel.set_parent ข้าม connection
  ไม่ได้: แต่ละหน้าต่างเป็น connection ของมันเอง) และไม่ได้อยู่กลางเจ้าของ; ปิดหน้าต่างหลักด้วย × ระหว่าง dialog เปิดอยู่ปิดโปรแกรม
  (Windows ไม่ยอมให้ปิด); FormClosing ของหน้าต่างที่สอง; `paint`/`print`; ของ Grid - แก้เซลล์ในช่องเอง (ตอนนี้เป็นกล่องเหนือหน้าต่าง), แถบเลือกหน้า (หน้าเปลี่ยนได้จากโค้ด
  ยังไม่มีแถบให้กด), แถวท้าย/ผลรวม (footer), ช่องติ๊กและ combo ในเซลล์, กล่อง find ของมันเอง, เลื่อนซ้ายขวาเมื่อคอลัมน์กว้างเกิน,
  export_pdf/print_preview (รอรายงานบน Linux); ของ TreeView - BeforeExpand (ต้องมี event ที่มีอาร์กิวเมนต์บน Linux), ปุ่ม ← → เปิด
  ปิดกิ่ง, ช่องติ๊ก, ลากวาง; ของ SplitContainer - เปลี่ยน Orientation ตอนรัน, FixedPanel; ของ toolbar - คำใบ้เมื่อชี้, เส้นคั่น, คำใต้ไอคอน (ToolbarText below), CheckedChanged; clipboard ของเดสก์ท็อป, รูปจากไฟล์, ช่องพิมพ์แบบอ่านอย่างเดียวที่หน้าจอ; ยังไม่ได้รันบนเครื่อง Linux จริง
  (Phai Desktop ใน VM); ตัวติดตั้ง Studio ยังไม่มี phai-ui-os และ phai-app (ใช้ได้จาก repository นี้)
- phai-app ยังอยู่ใน phai-os (ใช้ phai-wayland, phai-display, phai-input ของ phai-os และ session อื่นกำลังแก้ win.rs อยู่):
  phai-ui-os ใช้ด้วย path แบบที่ phai-data ใช้ phai-ssh; ย้ายเข้า Studio เมื่อเจ้านายสั่ง

## 3. ทำเป็นขั้น แต่ละขั้นมีของจริงให้เห็น

| ขั้น | ทำอะไร | หลักฐานว่าเสร็จ |
|---|---|---|
| ล1 | crate, หน้าต่าง, Label, Button, TextBox, CheckBox, RadioButton, ListBox, ComboBox, `message_box`, event หลัก (Click, Changed, Load, Closing), Timer | โปรแกรม sample และ score_book build เป็น Linux แล้วรันบน Phai Desktop (VM Alpine-Phai) พร้อมภาพหน้าจอ; บน Windows รันผ่าน phai-app ได้หน้าเดียวกัน |
| ล2 | เมนู, Tab, Panel/Group, Grid (phai-surface มี grid แล้ว), Dialog, เปิด/บันทึกไฟล์, clipboard | ฟอร์มที่ใช้ทุกตัวในขั้นนี้ ทั้งสองระบบ ได้ตำแหน่ง control ตรงกัน (test เทียบ layout จาก phai-form) |
| ล3 | Chart (phai-chart มี `trait Surface` อยู่แล้ว ทำอีกตัวบน `Painter`), Picture, Tree, ข้อความหลายบรรทัด | ภาพกราฟเดียวกันจาก Windows/Linux เทียบกัน |
| ล4 | พิมพ์/รายงาน, หน้าเว็บ (Phai Web Runtime), โปรแกรมใหญ่ (console ของ Phai Desk, Phai Database Studio) | Phai Database Studio รันบน Phai Desktop |

ระหว่างนี้ Studio บอกตอน build ว่าฟอร์มไหนใช้ control ที่ฝั่ง Linux ยังไม่มี (รายชื่อ control) - ไม่ build ผ่านแล้วไปพังตอนรัน.

## 4. "ถ้า..." ที่เตรียมไว้

- **ฟอร์มใช้ control ที่ฝั่ง Linux ยังไม่มี** → Studio บอกก่อน build ว่าตัวไหน; `os/<form>_ui.rs` ไม่ถูกเขียนครึ่ง ๆ.
- **`<form>.rs` เรียก Win32 ตรง** (`HWND`, `wm::`, `windows::`) → Studio หาให้และบอกบรรทัด; สิ่งที่คนต้องใช้บ่อย
  ยกขึ้นเป็น method ของ control แทน.
- **เครื่อง Linux ทั่วไป (ไม่ใช่ Phai OS)** → phai-app เป็น Wayland client: ต้องตรวจว่ามันใช้ protocol อะไรบ้าง
  แล้วลองบน desktop Wayland อื่นด้วย; X11 อย่างเดียวยังไม่รองรับ (บอกให้ชัดตอนรัน ไม่ใช่จอดำ).
- **ภาษาไทย** → ฟอร์มของ Phai OS แสดงไทยอยู่แล้ว (ใบไผ่, phai-calc); ใน ล1 ตรวจด้วยภาพบน Linux ว่าสระและ
  วรรณยุกต์ซ้อนถูก ("ไทยต้องถูกหรือไม่แสดงเลย"); ฟอนต์ติดไปกับโปรแกรม ไม่พึ่งเครื่องปลายทาง.
- **จอ HiDPI / ย่อขยาย** → ใช้ scale ของ phai-surface (`scaled.rs`).
- **path ไฟล์** (`\` กับ `/`, ไดรฟ์ C:) → method เปิด/บันทึกไฟล์คืน `PathBuf` ไม่ใช่ string.
- **ฟอร์มใหญ่ (พันแถวใน grid, หลายร้อย control)** → ใช้การวาดเฉพาะส่วนที่เห็นของ phai-surface; test ด้วยหมื่นแถว.
- **คนแก้ phai-ui (Windows) เพิ่ม method** → test ใน Studio เทียบรายชื่อ method ของ phai-ui กับ phai-ui-os
  ทุกครั้ง: ตัวที่ฝั่ง Linux ยังไม่มีต้องอยู่ในรายการ "ยังไม่ทำ" ที่เห็นได้ ไม่หายเงียบ.

## 5. ทางอื่นที่คิดแล้วไม่เลือก

- **แก้ phai-ui ข้างในให้มี backend สลับได้** - 26,661 บรรทัด, หลาย session แก้อยู่ทุกวัน, เสี่ยงทำโปรแกรม Windows
  ทุกตัวพัง. ทางที่เสนอไม่แตะ phai-ui เลย.
- **GTK / Qt** - เป็น C/C++ และต้องมีในเครื่องปลายทาง ขัดกับ "Rust ทั้งหมดผ่าน Phai Studio".
- **รัน .exe ผ่าน Wine หรือสะพานไผ่** - ใช้ลองได้ระหว่างรอ แต่ได้หน้าตา Windows บน Linux และพึ่งชั้นแปลอีกชั้น;
  สะพานไผ่มีไว้สำหรับโปรแกรม Windows ของคนอื่น โปรแกรมของเราเองควร build เป็น Linux ตรง ๆ.

## 6. สิ่งที่ขอให้เจ้านายตัดสิน

1. **ชื่อ crate**: `phai-ui-os` (หรือชื่ออื่นที่เจ้านายชอบ).
2. **phai-app ย้ายเข้ามาเป็น crate ของ Studio** - Studio ไม่ควรพึ่ง project ลูก แต่ phai-ui-os ต้องใช้ phai-app.
   เสนอยกโค้ด phai-app เข้า `crates/` ของ Studio แบบที่ phai-surface อยู่ในนี้ (ยกโค้ด ไม่เขียนใหม่) แล้ว phai-os
   ใช้จาก Studio; ทำร่วมกับ session ของ phai-os.
3. **เป้าแรกคือ Phai Desktop** (Wayland ผ่าน phai-app) แล้วค่อยขยายไป Linux desktop อื่น.
4. **ลำดับเทียบกับงานอื่น**: นี่คือข้อ 5 ใน docs/requests.md ("backend ของ phai-ui สำหรับ Phai Desktop") และ ด6/ด8
   ใน blueprint ของ phai-os (decision 41); เสนอเริ่ม ล1 ต่อจากงานที่เจ้านายสั่งอยู่ตอนนี้.
