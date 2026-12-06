# งานที่โปรเจกต์อื่นขอจาก Phai Studio

หลายโปรเจกต์ของไผ่ทำงานพร้อมกัน แต่ละ session แก้แค่ repo ของตัวเอง (D:\Project.Rust\CLAUDE.md "Working beside
other sessions") เมื่อโปรเจกต์ไหนต้องการให้ Studio ทำอะไรได้ ให้เขียนลงไฟล์นี้: **ใครขอ, ขออะไร, ทำไม, ของที่มีอยู่แล้ว
ให้ดูที่ไหน, เสร็จเมื่อไร** แล้ว session ของ Studio (หรือเจ้านาย) เลือกหยิบไปทำ เมื่อทำเสร็จให้ย้ายข้อนั้นไปไว้ในหัวข้อ
"ทำแล้ว" พร้อม commit ที่ทำ

หลักของเจ้านาย (2026-12-02): **"อะไรที่ ai ทำได้ phai studio ทำได้ ถ้าไม่ได้ ก็ไปแก้ phai studio ให้ทำได้"**
เมื่อ AI ทำอะไรด้วยมือในโปรเจกต์ใดได้ (หน้าตา shader ไอคอน หน้าเว็บ หน้าจอ) ขั้นต่อไปคือให้ Studio ทำสิ่งนั้นได้ คนจะได้ทำเองได้

## รอทำ

แผนของงานใหญ่ที่เหลือทั้งหมด (phai-browser และ phai-os ข้อ 1-6) พร้อมข้อที่รอเจ้านายตัดสิน: `docs/plan-big-requests.md` (2026-12-06)

### จาก phai-os (Phai Desktop และ Phai Server), 2026-12-02

เจ้านายสั่งให้ Phai Desktop ออกแบบด้วย Phai Studio ทั้งหมด (phai-os docs/blueprint.md ข้อ 7.1 ข้อ 41,
desktop/docs/plan.md หัวข้อ "ทุกหน้าจอผ่าน Phai Studio") ทุกหน้าจอของ Desktop จะเป็น `.phf` รันบน phai-ui
ลำดับที่เสนอคือ 1 ถึง 5 ข้อ 1-3 เริ่มได้เลยบน Windows ส่วนข้อ 5 รอชั้นล่างของ Desktop (phai-os ด1-ด4)

1. **ธีมแก้วหยดน้ำดำเขียว** (หน้าตาตามที่เจ้านายเลือก, phai-os blueprint ข้อ 2.6)
   - ของจริงที่ทำด้วยมือแล้ว: หน้าเว็บของ Phai Server, `phai-os/crates/phai-admin/src/look.rs` (CSS ทั้งหมด)
     ภาพ: `phai-os/server/out/shots/look/` ดูบน Windows ได้: `cargo run -p phai-admin --example preview` ใน phai-os
     แล้วเปิด http://127.0.0.1:8099/phai/ (PIN 123456)
   - ลักษณะ: พื้นดำ แผ่นแก้วใสสีเข้มลอย ขอบบนวาว ขอบล่างเข้ม แสงเขียวมรกตเรือง ปุ่มเป็นแคปซูลแก้วมีแสงเขียวข้างใน
     (ไม่ใช่เขียวทึบ: เจ้านายขอให้ปุ่มเหมือนปุ่ม "สถานะ") เมนูเป็นแคปซูลลอย รายการที่เลือกมีแคปซูลสว่างครอบ
   - เสร็จเมื่อ: เลือกธีมนี้ใน Studio แล้วฟอร์มที่ออกแบบ (บน Windows และบนเว็บ) ออกมาหน้าตาแบบเดียวกัน
2. **ฉากหลังที่วาดด้วยโค้ด** (ป่าไผ่ แสง 3D)
   - ของจริง: `phai-os/crates/phai-admin/src/glass.js` (WebGL: ป่าไผ่สี่ชั้น ข้อปล้อง ใบ แสงลอด ไหว เอียงตามมือถือ
     และเลนส์ที่ขอบแก้ว) กับ `grove.rs` (ภาพนิ่ง SVG ฉากเดียวกัน สำหรับเครื่องที่ไม่มี 3D)
   - เสร็จเมื่อ: ฟอร์มใน Studio ใส่ฉากหลังแบบนี้ได้ ปรับสี ความเร็ว จำนวนชั้นได้ และวาดได้ทั้งเครื่องที่มีและไม่มีการ์ดจอ
3. **ไอคอนชุดของไผ่**
   - ของจริง: `phai-os/assets/icons/` (27 รูป ขนาด 24 และ 16 ชื่อไทยใน `names.txt`), `assets/mark/` (ต้นไผ่),
     crate `phai-os/crates/phai-icon` (อ่านและตรวจ SVG ส่วนย่อย บอกบรรทัด วาดเป็นพิกเซล PNG) สเปก `phai-os/docs/icons.md`
   - เสร็จเมื่อ: เลือกไอคอนชุดนี้ให้ปุ่มและเมนูใน Studio ได้ และวาดหรือแก้ไอคอนใหม่ใน Studio โดยตัวตรวจของ `phai-icon` ผ่าน
4. **หน้าเว็บแบบ HTML ธรรมดา** (ไม่ใช่ WebAssembly)
   - ของจริง: หน้าแอดมินของ Phai Server `phai-os/crates/phai-admin` (Rust เขียน HTML เอง สเปก `phai-os/docs/admin.md`)
     ต้องเปิดได้บนมือถือเก่า ไม่ต้องมี JavaScript ไม่ต้อง HTTPS
   - เสร็จเมื่อ: ออกแบบหน้าเหล่านี้เป็น `.phf` ใน Studio แล้ว Studio เขียนเป็น HTML ฝั่งเซิร์ฟเวอร์ที่ `phaid` ตอบได้
5. **backend ของ phai-ui สำหรับ Phai Desktop**
   - ชั้นล่างที่ phai-os ทำ: `phai-wayland` (Wayland ของไผ่, ด1 เริ่ม 2026-12-02), ต่อด้วยการวาดลงจอ แป้นพิมพ์ ฟอนต์ไทย
   - เสร็จเมื่อ: โปรแกรมที่สร้างด้วย Studio รันบน Phai Desktop โดยไม่ต้องแก้โค้ด (phai-os desktop/docs/plan.md ขั้น 8 เดิม)

6. **เปลือกเดสก์ท็อปของ Phai Desktop** (เพิ่ม 2026-12-02 คืน)
   - ของจริงที่ทำด้วยมือแล้ว รันบนจอ VM ผ่าน DRM/KMS: `phai-os/crates/phai-display/src/shell.rs`
     (แถบเมนูบนสุด เมนูต้นไผ่ที่ค้นหาภาษาไทยได้ dock กลางด้านล่าง กรอบหน้าต่างแก้ว ปุ่มย่อ/ขยาย/ปิดด้านขวา)
     ภาพ: `phai-os/server/out/shots/desktop/vm-8-menu.png`, `vm-9-second.png`
     ดูบน Windows ได้: `cargo run -p phai-display --example preview -- out.png` ใน phai-os
   - หน้าตาที่เจ้านายเลือกแล้ว: เล็กและกระชับแบบ macOS (ตัวอักษร 12-14 px แถบสูง 28 px)
     ไอคอนใน dock ไม่มีการ์ดครอบ ปุ่มหน้าต่างอยู่ขวา
   - ตัวอักษรไทยของ Desktop วาดด้วย `phai-os/crates/phai-font` (อ่าน OpenType จัดรูปไทยด้วย GSUB/GPOS
     กว้างเท่า HarfBuzz) Studio ใช้ร่วมได้เมื่อ phai-ui วาดเองบน Phai Desktop
   - เสร็จเมื่อ: แถบเมนู dock และเมนูเป็นฟอร์ม `.phf` ใน Studio และ phai-display วาดจากฟอร์มนั้น
   - **ความคืบหน้า 2026-12-04**: ทำแล้วขั้นแรก (เจ้านาย: "ทุก project ต้องผ่าน phai studio เราก็แก้ไขให้ phai
     studio ทำได้เหมือนๆ กับที่แกทำ") ฟอร์ม `platform = "phai"` + crate `phai-surface` (docs/phaiform.md
     "ฟอร์มของ Phai OS") จัดการเซิร์ฟเวอร์ของ Phai Server เป็นฟอร์มแรก (`phai-os/crates/phai-display/src/server_manager.phf`)
     หน้าออกแบบของ Studio วาดฟอร์ม Phai เป็นแก้วหยดน้ำแล้ว (`apps/studio/src/phaiview.rs`) พร้อมไอคอนของโปรเจกต์
     (`phai-icon` ย้ายมาอยู่ใน Studio, Project > นำเข้าไอคอน) ที่เหลือ: ย้ายหน้าติดตั้ง หน้าเข้าสู่ระบบ ตั้งค่า
     แถบเมนู และ dock ตามมา (2026-12-06: dock เป็น `panel` class `dock` ของฟอร์ม Phai แล้ว ดู "ทำแล้ว 2026-12-06")
   - **ความคืบหน้า 2026-12-06 ค่ำ**: แถบบนสุดและแผงโปรแกรมเป็นฟอร์มได้แล้ว (ดู "ทำแล้ว 2026-12-06 ค่ำ") ที่เหลือฝั่ง phai-os:
     phai-display วาดแถบและแผงจากฟอร์มแทนโค้ดใน shell.rs

### จาก phai-browser: หน้าเว็บตอนรันวาดด้วยเครื่องยนต์ของไผ่ ไม่ใช่ Edge, 2026-12-06

**ความคืบหน้า 2026-12-06 เย็น**: ข้อ 1-4 ทำแล้ว (แผน ว1-ว6, docs/plan-big-requests.md "สถานะ ก." และ docs/webview.md)
บน Windows เสร็จตามข้อ "เสร็จเมื่อ"; ที่เหลือคือ **บน Phai Desktop** (ว7): Servo บน Alpine musl และ phai-app ฝั่ง phai-os

เจ้านายถาม (2026-12-06): CSS ที่ Phai Browser ทำได้แล้ว เอาไปใช้ใน Studio ได้ไหม "ในตอนออกแบบน่ะใช่ แต่ถ้าตอนรันล่ะ?"
แล้วสั่ง "จดไว้"

- **ตอนนี้ตอนรัน:** ฟอร์ม phai-ui วาดเอง (ไม่มี CSS), control `browser` ใช้ Microsoft Edge WebView2 ของเครื่องผู้ใช้
  (phaiform.md), โปรแกรมแบบเว็บ (`[package.metadata.phai-web]`) ขึ้นกับเบราว์เซอร์ที่ผู้ใช้มี ไม่มีทางไหนใช้เครื่องยนต์ของไผ่
  และบน Phai OS ไม่มี WebView2 เลย
- **ของที่มีแล้ว:** D:\Project.Rust\phai-browser: Servo กับ patch ของไผ่ (`patches/servo/`, `patches/stylo/`):
  เลขรายการ ตัวนับ `@counter-style` (เลขไทย ๑ ๒ ๓), containment, `content-visibility`, SVG ที่ CSS ของหน้าไปถึง;
  วัดผลไว้ใน `docs/conformance.md`. ตัวขับ Servo จากโปรแกรมของไผ่: `crates/phai-browser/src/page.rs`
  (`Page`: เปิดหน้า วาดลงพื้นผิว ส่งเมาส์ คีย์บอร์ด)
- **ขอ:**
  1. **`phai-web`: เครื่องยนต์เว็บของไผ่เป็น library ตอนรัน** (ย้ายส่วนขับ Servo ของ page.rs ออกมาเป็น crate) ให้ control
     `browser` ของ phai-ui ใช้แทน WebView2 ทั้งบน Windows และบน Phai Desktop; API เดิมคงไว้ (`navigate`, `message`,
     `postMessage` จากหน้าเว็บ) โปรแกรมเดิมไม่ต้องแก้
  2. ตัวเครื่องยนต์ใหญ่ (exe ราว 120 MB): ติดตั้งครั้งเดียวเป็นของกลางของเครื่อง (แบบที่ Edge WebView2 Runtime เป็น)
     ให้ทุกโปรแกรมใช้ร่วมกัน ไม่ใส่ไปกับทุกโปรแกรม
  3. โปรแกรมแบบเว็บของ Studio เปิดในหน้าต่างของไผ่เองด้วยเครื่องยนต์นี้ได้ (โหมด app) ไม่ต้องพึ่งเบราว์เซอร์ของผู้ใช้
  4. ตัวแปลงเลขของ CSS Counter Styles (`counter_styles.rs`: ไทย โรมัน จีน ฯลฯ ตามสเปก) แยกเป็น crate ที่ phai-ui
     (ListBox ที่มีเลข) และ phai-report (เลขหน้า) ใช้ร่วมกับ Phai Browser ได้
- **เสร็จเมื่อ:** ฟอร์มที่มี control `browser` เปิดหน้าที่มีรายการเลขไทยและ `@counter-style` ได้ถูก บน Windows ที่ไม่มี
  WebView2 และบน Phai Desktop; โปรแกรมเดิมที่ใช้ `browser` ทำงานเหมือนเดิม

### จากโปรเจกต์ลูกค้า (หน้าจอลมของลานจอดเฮลิคอปเตอร์), 2026-12-06

โปรเจกต์ลูกค้า (local เท่านั้น) หน้าจอลมของโปรแกรมนั้น
ภาพ: `docs/screens/live-link-thai.jpg` สเปกของหน้าจอ: `docs/spec.md` ข้อ 0.1 และ 7

1. **ชื่อเส้นของกราฟไม่แปลเป็นไทย**
   - เห็นที่: เปิด โปรแกรมด้วย `--thai` ชื่อเรื่องกราฟเป็นไทย ("ทิศลม (องศา)") แต่คำอธิบายเส้นยังเป็น "Wind 1",
     "Wind 1 2-minute mean" ทั้งที่ `text.rs` ของโปรแกรมมีคำแปลของแถว `items` ทั้งแถวแล้ว
   - สาเหตุ: `phai-form/src/codegen.rs` (Kind::Chart) ส่ง `items` ให้ `set_data_text` ตรง ๆ ไม่ผ่าน `t()`
     ต่างจาก `text` ที่ผ่าน `t()` (live.rs และ web.rs ก็เช่นกัน)
   - ขอ: ชื่อในแถวแรกของกราฟ (ชื่อหมวดและชื่อแต่ละเส้น) ผ่านคำแปลของโปรแกรม แปลทีละชื่อ ("Wind 1" -> "ลม 1")
     ไม่ใช่ทั้งแถว เพื่อให้ชื่อเดียวกันในหลายกราฟแปลครั้งเดียว และ `TEXTS` ที่ Studio เขียนมีชื่อเหล่านี้
     เทสต์คำแปลของโปรเจกต์จึงจับได้เมื่อลืมแปล
   - เสร็จเมื่อ: ฟอร์มที่มี chart เปิดด้วยภาษาไทยแล้วคำอธิบายเส้นเป็นไทย ทั้ง Windows และเว็บ
2. **กราฟชนิดใหม่ใน phai-chart: `compass` และ `windrose`**
   - ทำไม: หน้าจอลมของลานจอดเฮลิคอปเตอร์ต้องมีหน้าปัดเข็มทิศต่อเซนเซอร์ และ wind rose (ระบบเดิมมีทั้งสองอย่าง)
     phai-chart วันนี้มี bar column line area pie doughnut ไม่มีแบบวงกลมตามทิศ
   - `compass`: หน้าปัด 0-360 (N ด้านบน หมุนตามเข็มนาฬิกา, ขีดทุก 10 องศา, N E S W / เหนือ ออก ใต้ ตก)
     เข็มได้หลายเข็มตามจำนวนเส้น (เช่น ขณะนั้น + เฉลี่ย 2 นาที + เฉลี่ย 10 นาที) แต่ละเข็มมีสีของตัว
     ตัวเลขทิศสามหลัก (007°) กลางหน้าปัด, ช่วงทิศที่ห้ามบินแรเงาได้ (เช่น 120°-200°), ไม่มีค่า = ไม่วาดเข็ม (ไม่ใช่ชี้ 0)
   - `windrose`: แกนทิศ 16 หรือ 36 ช่อง แต่ละช่องซ้อนเป็นชั้นตามช่วงความเร็ว (เช่น 0-5, 5-10, 10-20, >20 นอต)
     ความยาวเป็นร้อยละของเวลา, วง calm % ตรงกลาง, คำอธิบายช่วงความเร็ว
   - รับไหว: ลมที่ทิศ 359° กับ 001° อยู่ช่องเดียวกัน (ช่องกลางที่ 0°), อัปเดตทุก 1 วินาทีโดยไม่กะพริบ,
     ย่อขยายหน้าต่างแล้วยังกลม, ตัวอักษรไทยของทิศ
   - เสร็จเมื่อ: ใส่ chart_type `compass` หรือ `windrose` ในฟอร์ม `.phf` ได้ Studio วาดในหน้าออกแบบ
     และโปรแกรมตั้งค่าได้ด้วย `add_point`/`set_data_text` แบบเดียวกับกราฟอื่น

## ทำแล้ว

### 2026-12-06 ค่ำ: phai-os ข้อ 6 แถบบนสุดและแผงโปรแกรม (ยกโค้ดจาก phai-display มาแก้)

- **แถบบนสุด**: `panel` class `menubar` รับไอคอน (`@mark ไผ่`) และด้านขวา (บรรทัด `>` แล้วภาษา เสียง นาฬิกา) ยกจาก
  `shell::menubar`; `menu::set_bar_words` เปลี่ยนคำช่องเดียว; `phai_surface::When` วันเวลาไทย พ.ศ. ยกจาก `shell::When`
- **แผงโปรแกรม**: `panel` class `launcher` (`phai_surface::launcher`) ยกจาก `shell::menu`, ส่วนวาดของมัน และปุ่มใน main.rs
  ของ phai-display; ค้นหาไทย `phai_surface::find` (ไม่สนวรรณยุกต์ พิมพ์ผิดแป้นก็เจอ); ↓ เลื่อนแผงตามได้ (ของเดิมเลือกได้
  เฉพาะที่เห็นอยู่บนจอ); `Painter::clip` ใหม่ ตัดส่วนเนื้อที่เลื่อน
- เอกสาร: docs/phaiform.md "แถบเมนู" และ "แผงโปรแกรม" · เทสต์: phai-surface 60 + 5 ผ่าน
- **phai-os ต้องทำต่อ**: (1) `Painter::clip` ใน `Surface` ของ phai-display (ตั้ง `c.clip` ตามที่ให้ คืนค่าเดิมเมื่อ None)
  ไม่อย่างนั้นแผงที่เลื่อนจะวาดล้นช่องค้นหา (2) วาดแถบบนสุดและแผงโปรแกรมจากฟอร์ม `.phf` แทน `shell::menubar`/`shell::menu`
  แล้วลบโค้ดเดิม (3) phai-display ใช้ `phai_surface::When` แทน `shell::When` ได้

### 2026-12-06: phai-os ข้อ 7-11 (เจ้านาย: "ทำตามลำดับทั้งหมดเลย")

ทำใน phai-surface / phai-icon / phai-form / Studio เอกสาร: `docs/phaiform.md` หัวข้อ "ฟอร์มของ Phai OS"

- **ข้อ 11 combo** (5dc927f, 99b9f07 ทำวันที่ 2026-12-05): `kind = "combo"` ในฟอร์ม Phai ครบตามที่ขอ
  **เหลือฝั่ง phai-os**: แผงควบคุม > ระบบ ใช้ combo ความละเอียดกับขนาดตัวอักษรแทนปุ่มแถว
- **ข้อ 9 ไม่ใช้ตัวหนา และปุ่มตัวเลือก** (8982e5e): คำบนปุ่ม แถว nav ที่เลือก แถวที่เลือกของ list และหัว dialog เป็นตัวธรรมดา
  (หนาเฉพาะ `heading` และ control ที่ฟอร์มใส่ `bold`); ปุ่ม class `choice` ที่เลือกอยู่สว่างแบบ primary,
  `live.check_choice(&["s1", "s2"], "s2")` เทสต์ `no_bold_and_the_choice_chosen_is_lit`
  **เหลือฝั่ง phai-os**: `control_panel.phf` ใส่ class `choice` ให้ปุ่มตัวเลือก แล้วลบ `mark` ("• ") ใน control_panel.rs
- **ข้อ 10 list แบบแอปที่ติดตั้ง** (161caf4): `list` class `compact` (แถว 44/32 px รูป 24 px), `Row::cells([...])` ช่องชิดขวาเป็นคอลัมน์,
  `Row::menu([...])` ปุ่ม "…" ท้ายแถว `FORM.click_list` เปิดเมนูใต้ "…" แล้ว `live.row_choice(menu_id)` ได้ (list, แถว, คำ)
  เทสต์ `a_compact_list_with_cells_and_a_menu`, `installed_apps_rows_with_cells_and_a_menu`
  **เหลือฝั่ง phai-os**: `cp_fill` ใส่ cells และ menu ของแถว, ส่ง `Program::menu(id)` ของเมนูแถวไปที่ `row_choice`
- **ข้อ 8 ชุด cursor** (6a27520): `phai-icon check ../phai-os/assets/cursors/*.svg` ผ่านครบ 34 ไฟล์ (โฟลเดอร์ `cursors/` อ่านแบบ Mark
  และต้องมี `hotspot X Y` ในกรอบ, `phai_icon::cursor`); `.phj` มี `cursors = "assets/cursors"`; ช่อง Cursor ในฟอร์ม Phai เลือกจาก cursor
  ของโปรเจกต์ หน้าออกแบบวาด cursor ที่มุมขวาล่างของ control; `cursor = "pointer"` เขียนเป็นคลาส `cursor-pointer` แล้ว
  `FORM.cursor_at` คืนรูปนั้น (`Control::cursor`) **เหลือฝั่ง phai-os**: ใส่ `cursors = "assets/cursors"` ใน `.phj` ของ phai-os,
  ใส่ `cursor = ...` ในฟอร์มแทนการเดาจาก class, phai-display วาด cursor จากไฟล์เหล่านี้
- **ข้อ 7 genie และ dock** (c23a824): `panel` class `dock` (ไอเท็มจาก `live.docks`, พอง 1.5/1.3/1.1, กระจกขยาย, จุด, ชื่อ, `FORM.dock_hit`)
  และ `phai_surface::genie` (`genie::rows` สำหรับผ้าใบใดก็ได้, `Pixels::genie` วาดให้) เทสต์ `a_dock_in_a_form`, `it_swells_as_a_mac_s_does`,
  `it_pours_into_the_tile_and_comes_out`, `the_genie_pours_a_picture`
  **เหลือฝั่ง phai-os**: shell.rs ใช้ `phai_surface::dock` และ `genie::rows` แทนของที่เขียนเอง (ยังไม่ได้ build phai-os กับรุ่นนี้)

### 2026-12-05: คำขอของ phai-office (R1) และ phai-os (ว1 ข้อ 1-5)

เจ้านายสั่ง "ทำคำขอใน requests.md ต่อเลย" ทำใน phai-surface (ฟอร์มของ Phai OS ซึ่ง phai-app รันได้ทั้งบน Phai OS และ Windows)
เอกสาร: `docs/phaiform.md` หัวข้อ "ฟอร์มของ Phai OS" ข้อ "เพิ่ม 2026-12-05" ฟอร์มตัวอย่างที่มีครบทุกตัว:
`crates/phai-surface/tests/office/office.phf` (โค้ดเขียนด้วย `phai-studio gen`) เทสต์ `crates/phai-surface/tests/office_form.rs`
(ดู commit ด้วย `git log -- crates/phai-surface/src/document.rs`)

- **phai-office R1 control หน้าเอกสาร**: `panel` class `document` + `phai_surface::Doc` (`document.rs`) หน้า A4 บนพื้นเทา เลื่อน
  ซูม (คงจุดใต้เมาส์) รูปของแต่ละหน้าจากโปรแกรมตัดให้พอดี control, `click_doc` / `Doc::nearest` ได้หน้าและตำแหน่งบนหน้า
  (สำหรับวาง caret และลากเลือก) caret กะพริบและส่วนที่เลือกวาดเหนือหน้า แป้นพิมพ์ทุกตัวคืนให้โปรแกรม เทสต์: คลิกแล้วพิมพ์
  "สวัสดี" ทีละตัว คลิกกลางคำแล้ว caret อยู่หลังสระ Backspace ลบสระตัวที่พิมพ์ท้าย, เลื่อน ซูม ตัดรูป
  **เหลือ**: phai-app ต่อ pointer/ล้อ/Ctrl+ล้อ (ซูม) ไปที่ `click_doc` `scroll` `zoom_to`; IME ของ Windows ใน phai-app;
  Phai Office ใช้จริง (`phai-layout` วาดหน้าเป็น `Picture`)
- **phai-os ว1 ข้อ 1 `gen`**: มีอยู่แล้วเป็น `phai-studio --gen [--check] FORM.phf|โฟลเดอร์` เพิ่ม `phai-studio gen FORM.phf`
  ตามที่ขอ เทสต์ `gen::tests::a_phai_forms_code_is_what_studio_writes` (ผลตรงกับที่ Studio บันทึก ไม่แตะ main.rs)
- **ข้อ 2 รูป RGBA ลง panel**: `live.set_image(id, w, h, rgba)` / `clear_image` ลง `panel` หรือ `picture` คงสัดส่วน อยู่กลาง
- **ข้อ 3 control รายการ**: `list`/`listbox` (`list.rs`) แถวมีรูปหรือไอคอน ชื่อ บรรทัดรอง, `click_list`, ↑ ↓ Home End ผ่าน
  `type_key`, `scroll`, `live.chosen(id)` **เหลือ**: phai-app เรียก `click_list` และบอกโปรแกรมเมื่อแถวที่เลือกเปลี่ยน
  (เช่น `Program::chose(id, index)`) แล้วศูนย์โปรแกรมเลิกวาดเอง
- **ข้อ 4 password**: `edit` class `password` วาดจุด (เทสต์: รหัสยาวเท่ากันวาดเหมือนกัน คลิกระหว่างจุดได้ตำแหน่งตัวอักษรถูก)
  `FORM.copy_words` ไม่ให้ของรหัสผ่าน **เหลือ**: phai-app `clipboard_key` ใช้ `copy_words` แล้ว phai-users เลิกทำเอง
- **ข้อ 5 Tab**: `FORM.tab(&mut live, back)` **เหลือ**: phai-app ส่ง `Key::Tab` (และ Shift+Tab ซึ่ง `Key` ยังไม่มี) ไปที่ `tab`
