# งานที่โปรเจกต์อื่นขอจาก Phai Studio

หลายโปรเจกต์ของไผ่ทำงานพร้อมกัน แต่ละ session แก้แค่ repo ของตัวเอง (D:\Project.Rust\CLAUDE.md "Working beside
other sessions") เมื่อโปรเจกต์ไหนต้องการให้ Studio ทำอะไรได้ ให้เขียนลงไฟล์นี้: **ใครขอ, ขออะไร, ทำไม, ของที่มีอยู่แล้ว
ให้ดูที่ไหน, เสร็จเมื่อไร** แล้ว session ของ Studio (หรือเจ้านาย) เลือกหยิบไปทำ เมื่อทำเสร็จให้ย้ายข้อนั้นไปไว้ในหัวข้อ
"ทำแล้ว" พร้อม commit ที่ทำ

หลักของเจ้านาย (2026-12-02): **"อะไรที่ ai ทำได้ phai studio ทำได้ ถ้าไม่ได้ ก็ไปแก้ phai studio ให้ทำได้"**
เมื่อ AI ทำอะไรด้วยมือในโปรเจกต์ใดได้ (หน้าตา shader ไอคอน หน้าเว็บ หน้าจอ) ขั้นต่อไปคือให้ Studio ทำสิ่งนั้นได้ คนจะได้ทำเองได้

## รอทำ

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
     แถบเมนู และ dock ตามมา

7. **ท่าทางแบบหยดน้ำ** (เพิ่ม 2026-12-04 ทำด้วยมือใน phai-display วันที่ 3)
   - genie: หน้าต่างไหลเข้า/ออกจากไอคอนใน dock หรือจากปุ่มที่กดเปิด (`phai-os/crates/phai-display/src/canvas.rs`
     `Canvas::genie`, ใช้ใน main.rs `ghost`/`come_out`) 3 วินาทีตามที่เจ้านายเลือก
   - สปริงหยดน้ำ: ย้ายมาอยู่ใน `phai-surface::spring` แล้ว ปุ่มในฟอร์ม Phai พองเด้งเองแล้ว
   - dock สมดุลแบบ Mac (ไอคอนที่ชี้ 1.5 เท่า ข้างๆ 1.3 และ 1.1 แถวแยกให้ กระจกขยายตาม) และหลอดแก้วน้ำมรกต
     (`phai_surface::liquid_bar`) ภาพ: `phai-os/desktop/out/shots/dock-balanced.png`, `server/out/shots/progress-liquid.png`
   - เสร็จเมื่อ: genie และ dock เป็นของ phai-surface ใช้ได้กับทุกโปรแกรมที่ทำด้วย Studio มีเทสต์

8. **ชุด cursor ของไผ่** (เพิ่ม 2026-12-05 เจ้านาย: "ทำชุด cursor ของไผ่เลย ให้ครบ")
   - ทำด้วยมือแล้วใน phai-os: `assets/cursors/` 34 รูปตามชื่อของ Wayland cursor-shape (เท่ากับ `cursor` ของ CSS)
     เป็น SVG ชุดย่อยของ phai-icon สีตายตัว (อ่านแบบ `Kind::Mark`) จุดชี้เขียนในคอมเมนต์ `hotspot X Y`
     `wait` และ `progress` หมุนได้ (กลุ่ม `rotate(0 ...)`) ภาพรวม: `cargo run -p phai-display --example cursors -- out.png`
   - ที่ Studio ต้องทำ: `phai-icon check` อ่าน `/cursors/` แบบ Mark (ตอนนี้รู้จักแค่ `/mark/` และ `/apps/`
     จึงฟ้องสี `#rrggbb`), Studio แสดงชุด cursor ของโปรเจกต์ (เช่น `cursors = "assets/cursors"` ใน .phj)
     และให้ฟอร์มกำหนด cursor ของ control ได้ (`cursor = "pointer"`) แทนที่ phai-display เดาจาก class
   - เสร็จเมื่อ: `phai-icon check assets/cursors/*.svg` ผ่าน และเห็นชุด cursor ใน Studio

9. **ฟอร์ม Phai: ไม่ใช้ตัวหนา และปุ่มตัวเลือกที่เลือกอยู่** (เพิ่ม 2026-12-05 เจ้านาย: "font ก้ไม่ต้องเอา bold ด้วย")
   - ตอนนี้ phai-surface วาดคำบนปุ่มแคปซูล แถว nav ที่เลือก และแถวที่เลือกของ list เป็นตัวหนา เจ้านายไม่เอาตัวหนา
     (ยกเว้น `heading` ที่ใหญ่อยู่แล้ว) ให้เป็นตัวธรรมดาเป็นค่าเริ่มต้น เว้นแต่ฟอร์มสั่ง `bold`
   - ปุ่มตัวเลือก: class `choice` (หรือปุ่มที่อยู่ใน `live.checked`) วาดแคปซูลสว่างแบบ primary เมื่อเลือกอยู่
     แทนที่ phai-os ใส่ "• " หน้าคำเอง (`phai-os/crates/phai-display/src/control_panel.rs` ฟังก์ชัน `mark`)
   - ที่ใช้อยู่: แผงควบคุม `phai-os/crates/phai-display/src/control_panel.phf` (ขนาดจอ, หน้าต่างเปิดปิด, แป้นพิมพ์)
   - เสร็จเมื่อ: แผงควบคุมไม่มีตัวหนาและเห็นตัวเลือกที่เลือกอยู่โดยไม่มี "•" มีเทสต์

10. **list แบบ "แอปที่ติดตั้ง" ของ Windows: แถวบาง ช่องข้อมูล และเมนู "…" ของแต่ละแถว** (เพิ่ม 2026-12-05
    เจ้านายให้ดูหน้า Installed apps ของ Windows)
   - ตอนนี้ phai-os ใส่รุ่น ผู้ทำ วันที่ และขนาด ไว้ในบรรทัดรองของแถว (`Row::more`) เป็นคำต่อกันด้วย " · "
     (`phai-os/crates/phai-display/src/main.rs` ฟังก์ชัน `cp_fill`, `shell::program_line`)
   - ที่ Studio ต้องทำใน phai-surface: `list` class `compact` (แถวบาง ไอคอน 24 px), ช่องด้านขวาของแถว
     (`Row::cells` หรือ `columns` ที่มีอยู่แล้วของ list ฝั่ง Windows) เช่นขนาดชิดขวา และปุ่ม "…" ท้ายแถวที่เปิดเมนูของแถว
     (`Row::menu(["เปลี่ยนชื่อ", "ถอนโปรแกรม"])` คลิกแล้วโปรแกรมได้ id ของแถวกับคำที่เลือก)
   - ที่ใช้อยู่: แผงควบคุม หน้าโปรแกรม `phai-os/crates/phai-display/src/control_panel.phf` (`apps`) ซึ่งตอนนี้มีปุ่ม
     ถอนโปรแกรม ชื่อใหม่ และเปลี่ยนชื่อ อยู่ใต้รายการ จะย้ายเข้าเมนู "…" ของแถว
   - เสร็จเมื่อ: แถวบางมีชื่อ รุ่น ผู้ทำ วันที่ ขนาดชิดขวา และเมนู "…" ทำงาน มีเทสต์

11. **combo ในฟอร์มของ Phai OS (phai-surface)** (เพิ่ม 2026-12-05 เจ้านาย: "ใส่ไปให้หมด ใน display ทำเป็น combobox")
   - ฟอร์ม Windows มี `combo` แล้ว แต่ฟอร์ม `platform = "phai"` ยังไม่มี (`phai-studio --gen` บอกว่ายังไม่รับชนิดนี้)
   - ที่ต้องการ: `kind = "combo"` ใน phai-surface วาดเป็นแคปซูลแก้วหยดน้ำ มีคำที่เลือกอยู่และลูกศร คลิกแล้วรายการเปิดลงมา
     (เลื่อนด้วยล้อได้เมื่อยาว) เลือกด้วยเมาส์หรือ ↑ ↓ Enter Esc, `items = [...]` ในฟอร์ม และโปรแกรมตั้งรายการตอนรันได้
     (`live.set_items(id, [...])`, `live.choose(id, index)`, `live.chosen_index(id)`), เหตุการณ์ `on_change` เมื่อเลือกค่าใหม่
   - ที่จะใช้: แผงควบคุม > ระบบ ของ Phai Desktop (`phai-os/crates/phai-display/src/control_panel.phf`) แทนปุ่มแถว
     - ความละเอียด: ตามจอ + ทุกโหมดที่จอมี (phai-drm `Screen::modes`) แทนปุ่ม 1280×800 / 1600×900 / 1920×1080
     - ขนาดตัวอักษร: ตามจอ + 100 125 150 175 200 225 250 300 350 % (ชุดของ Windows) แทนปุ่ม 4 ปุ่ม
   - เสร็จเมื่อ: แผงควบคุมใช้ combo สองตัวนี้ วาดถูกทุก scale (100-200 %) และมีเทสต์คลิก/แป้นพิมพ์/on_change
   - **ความคืบหน้า 2026-12-05** (เจ้านายให้ session ของ phai-os ทำใน Studio: "Yes, do it in Studio"): `combo` ในฟอร์ม Phai
     ทำแล้ว (`crates/phai-surface/src/combo.rs`, `Form::click_combo` / `combo_key`, `Live::set_items` / `choose` /
     `chosen_index` / `close_combos`, รายการเปิดวาดใน `draw_over`; phai-form เขียนรายการลงคำของ control และ `on_change`
     เป็นเมธอด; หน้าออกแบบของ Studio แสดง combo) เทสต์: `combo::tests`, `tests::a_combo_opens_chooses_and_closes`,
     `surface::tests::a_phai_combo_carries_its_items_and_its_change`; docs/phaiform.md. เหลือฝั่ง phai-os: แผงควบคุมใช้ combo สองตัวนี้

### จาก phai-browser: หน้าเว็บตอนรันวาดด้วยเครื่องยนต์ของไผ่ ไม่ใช่ Edge, 2026-12-06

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

### จาก phai-os ที่บันทึกไว้ก่อนหน้า

- `text::tests::every_table_property_has_thai_help` ล้มอยู่ก่อนแล้ว (พบ 2026-12-01 ตอนเพิ่มไฟล์โปรเจกต์ `.phj`)

## ทำแล้ว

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
