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
   - **ความคืบหน้า 2026-12-07** (session ของ Studio, เจ้านาย: "ทำข้อต่อไปของธีมเลย"): ใส่ได้แล้ว `window { background-image:
     grove(สี, ชั้น, ความเร็ว) }` ยก grove.rs (ฉาก) และการไหวของ glass.js มาเป็น `phai_theme::backdrop` วาดด้วย CPU บน Windows,
     Phai OS (`phai_surface::backdrop`) และหน้าออกแบบ เว็บเป็น SVG ไหวด้วย SMIL (ไม่ต้องมีการ์ดจอทุกที่) แก้วฝ้า `backdrop-filter:
     blur()` ด้วย ชุดธีม `phai:grove` ที่เหลือของข้อนี้: เลนส์และแสงขอบ 3D ของ glass.js ด้วยการ์ดจอ (WebGL บนเว็บ, wgpu บนเครื่อง)
   - **ความคืบหน้า 2026-12-07 บ่าย**: บนเว็บทำแล้ว (glass.js ยกมาเป็น `phai-form/src/glass.js`: สี ชั้น ความเร็วของธีม เลนส์และแสงขอบที่ทุก
     control แก้วฝ้า) ที่เหลือ: เลนส์บน Windows/Phai OS ด้วยการ์ดจอ ต้องใช้ wgpu ซึ่งยังไม่มีในโปรเจกต์ (ต้องดาวน์โหลด: รอเจ้านายอนุญาต)
   - **ความคืบหน้า 2026-12-07 เย็น: ครบตาม "เสร็จเมื่อ" แล้ว** (เจ้านายอนุญาตให้โหลด wgpu): crate `phai-gpu` วาดฉากเดียวกับ glass.js ด้วยการ์ดจอ
     (เลนส์ แสงขอบ ไหว สี ชั้น ความเร็วของธีม) ให้ Windows และ Phai OS (feature `gpu`) เครื่องไม่มีการ์ดใช้ป่าไผ่ของ CPU สิ่งที่ phai-os
     ทำต่อเองได้: เปิด feature `gpu` ของ phai-surface ใน phai-display; ส่งการเอียง/เมาส์เข้า `Scene::tilt` (ตอนนี้ 0)
3. **ไอคอนชุดของไผ่**
   - ของจริง: `phai-os/assets/icons/` (27 รูป ขนาด 24 และ 16 ชื่อไทยใน `names.txt`), `assets/mark/` (ต้นไผ่),
     crate `phai-os/crates/phai-icon` (อ่านและตรวจ SVG ส่วนย่อย บอกบรรทัด วาดเป็นพิกเซล PNG) สเปก `phai-os/docs/icons.md`
   - เสร็จเมื่อ: เลือกไอคอนชุดนี้ให้ปุ่มและเมนูใน Studio ได้ และวาดหรือแก้ไอคอนใหม่ใน Studio โดยตัวตรวจของ `phai-icon` ผ่าน
   - **ทำแล้ว 2026-12-08** (เจ้านาย: "เริ่มข้อ 3 เลย"): ดู "ทำแล้ว 2026-12-08: phai-os ข้อ 3"
4. **หน้าเว็บแบบ HTML ธรรมดา** (ไม่ใช่ WebAssembly)
   - ของจริง: หน้าแอดมินของ Phai Server `phai-os/crates/phai-admin` (Rust เขียน HTML เอง สเปก `phai-os/docs/admin.md`)
     ต้องเปิดได้บนมือถือเก่า ไม่ต้องมี JavaScript ไม่ต้อง HTTPS
   - เสร็จเมื่อ: ออกแบบหน้าเหล่านี้เป็น `.phf` ใน Studio แล้ว Studio เขียนเป็น HTML ฝั่งเซิร์ฟเวอร์ที่ `phaid` ตอบได้
   - **ความคืบหน้า 2026-12-13** (session ของ Studio, เจ้านาย: "เริ่มทำทั้งหมดเลย"): ฝั่ง Studio ครบ: `phai_surface::html` เขียนฟอร์ม Phai
     (`platform = "phai"`) กับ Live ของมันเป็น HTML ธรรมดา (เรียงตามที่คนอ่าน ซ่อนแล้วไม่อยู่ในหน้า escape ทุกคำ ไม่มี JavaScript ไอคอนจากตัววาดของโปรแกรม)
     และ `html::post` อ่าน POST กลับเข้า Live บอกปุ่มที่กด (ปุ่มที่ซ่อนหรือปิดอยู่กดด้วย request ปลอมไม่ได้) phai-studio 55201e3
     หน้าแรกของ phaid ที่เป็นฟอร์มแล้ว: **เปิดปิดเครื่อง** (`phai-admin/src/power.phf`, phai-os 3db8245) ที่เหลือ: หน้าอื่นของ phai-admin
     (เข้าสู่ระบบ ผู้ใช้ แชร์ สำรอง ติดตั้ง) ทีละหน้า โดย session ของ phai-os หรือของ Studio; ยังไม่ได้ลองบนมือถือจริง
   - **ทำแล้ว 2026-12-13** (session ของ phai-os, เจ้านาย: "จัดการเลย"): ทุกหน้าของ phai-admin เป็นฟอร์มของ Studio แล้ว
     (เข้าสู่ระบบ ลืมรหัสผ่าน ผู้ใช้และกลุ่ม ถามก่อนลบ แชร์ไฟล์ สำรองข้อมูล ติดตั้ง กำลังติดตั้ง และเปิดปิดเครื่องเดิม)
     Studio โตตาม: ไอคอนหน้า label, label class `section`, class ของ edit ที่บอกแป้นพิมพ์มือถือ, list ที่อ่านอย่างเดียว
     (docs/phaiform.md "ฟอร์มของ Phai OS เป็นหน้าเว็บธรรมดา") ลองบน QEMU: เข้าระบบ กดปุ่มทุกกลุ่มของหน้าผู้ใช้ เปิดปิดแชร์ สำรองจริง
     ทุกปุ่มบรรทัดเดียวที่ 280-1280 px ยังไม่ได้ลองบนมือถือเครื่องจริง
5. **backend ของ phai-ui สำหรับ Phai Desktop**
   - ชั้นล่างที่ phai-os ทำ: `phai-wayland` (Wayland ของไผ่, ด1 เริ่ม 2026-12-02), ต่อด้วยการวาดลงจอ แป้นพิมพ์ ฟอนต์ไทย
   - เสร็จเมื่อ: โปรแกรมที่สร้างด้วย Studio รันบน Phai Desktop โดยไม่ต้องแก้โค้ด (phai-os desktop/docs/plan.md ขั้น 8 เดิม)

6. **เปลือกเดสก์ท็อปของ Phai Desktop** (เพิ่ม 2026-12-02 คืน) **ทำแล้ว 2026-12-08**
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
   - **ความคืบหน้า 2026-12-08** (เจ้านาย: "ทุกอย่าง ต้องออกจาก phai studio ทั้งหมด", "แก้เลย แกเป็นพี่ใหญ่"; Studio's session):
     **แผงโปรแกรมของ phai-display มาจากฟอร์มแล้ว** `phai-os/crates/phai-display/src/programs.phf` (panel class `launcher`)
     `programs.rs` ให้รายการโปรแกรม หมวด ปักหมุด และที่ยืนบน dock; main.rs คลิก ล้อ ปุ่ม แสงใต้ตัวชี้ผ่าน `FORM` ทั้งหมด;
     `shell::menu` `Menu` `MenuItem` `menu_apps` `CELL` และโค้ดวาดแผงใน shell.rs ลบแล้ว ภาพก่อน/หลังต่างกัน 263 จุดจาก 1.6 ล้าน
     (สีคำ "ค้นหาโปรแกรม" มาจากธีม) Studio โต: `Launcher::text_k` (แผงโตตามขนาดตัวอักษรของเดสก์ท็อป), `Painter::app_icon`
     (ไอคอนสีของโปรแกรม) และ `Painter::shadow` (เงาเบลอ) ที่ painter ให้ของตัวเองได้ ยังไม่ได้ลองบน VM
     ที่เหลือ: แถบบนสุด (menubar ต้องโต: แท็บหน้าต่าง แบตเตอรี่ ก/A กับ Caps ปุ่มไดรฟ์) แล้ว dock แล้ว `phai_surface::When`
   - **ความคืบหน้า 2026-12-08 ดึก** (เจ้านาย: "ทำแถบบนต่อ"; Studio's session): **แถบบนสุดของ phai-display มาจากฟอร์มแล้ว**
     `phai-os/crates/phai-display/src/topbar.phf` (panel class `menubar top`) `topbar.rs` บอกสถานะ (นาฬิกา แบตเตอรี่ เสียง ภาษา
     ไดรฟ์ หน้าต่าง ที่ซ่อนตอนติดตั้ง); main.rs คลิก ล้อ แสงใต้ตัวชี้ผ่าน `FORM`; เมนูไผ่วาดช่องไผ่ด้วย `menu::draw_bar_title`;
     `shell::MenuBar` `menubar()` `tabs()` `mb_base` `mb_icon_y` และโค้ดวาดแถบลบแล้ว Studio โต: `menu::Bar`/`BarTab`
     (docs/phaiform.md "แถบเมนู"), `set_bar_icon`, `draw_bar_title`, `@icon:accent`, class `top`, ฟอร์ม Phai สูงได้ตั้งแต่ 16
     ภาพก่อน/หลัง: ช่องตรงเดิม ต่างตรงที่ช่องขวาห่างกันเท่ากันขึ้น นาฬิกาเลื่อนซ้ายราว 6 px ไผ่เลื่อนขวาราว 7 px แท็บของโปรแกรม
     ไผ่ที่ไม่มีไอคอนสีได้ไอคอนเส้นแทนช่องว่าง ยังไม่ได้ลองบน VM
     ที่เหลือ: dock แล้ว `phai_surface::When` แทน `shell::When`
   - **ความคืบหน้า 2026-12-08 ดึก** (เจ้านาย: "ทำต่อ"; Studio's session): **dock ของ phai-display มาจากฟอร์มแล้ว**
     `phai-os/crates/phai-display/src/dock.phf` (panel class `dock ghost`) `dock.rs` บอกโปรแกรมที่ปักและหน้าต่างที่เปิด main.rs คลิก
     ลากสลับ genie แสงใต้ตัวชี้ผ่าน `FORM`; `shell::Dock` `dock()` `dock_slot` และโค้ดวาด dock ลบแล้ว Studio โต: class `ghost` ของ dock
     (ไม่มีแก้ว), `Painter::app_icon_lit`, `dock::first_letter`, `dock::slot` ยังไม่ได้ลองบน VM ที่เหลือ: `phai_surface::When`
   - **ทำแล้ว 2026-12-08 ดึก** (ครบตาม "เสร็จเมื่อ": แถบเมนู dock และเมนูไผ่เป็นฟอร์ม `.phf` และ phai-display วาดจากฟอร์ม): ดู
     "ทำแล้ว 2026-12-08: phai-os ข้อ 6" หน้าจออื่นที่ยังเขียนในโค้ดของ shell.rs (เข้าสู่ระบบ ติดตั้ง การตั้งค่าด่วน เมนูไผ่ เมนูคลิกขวา
     สลับหน้าต่าง Snap) ย้ายมาทีละชิ้นตามกฎ "ทุกอย่าง ต้องออกจาก phai studio ทั้งหมด" ไม่ใช่ส่วนของข้อนี้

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

### จาก phai-saphan: PWA บนเครื่องจริง และส่วนที่เหลือของ "มือถือไปทาง PWA", 2026-12-10

ส่วนที่ทำแล้วอยู่ใน "ทำแล้ว" ข้อ 2026-12-10 (commit 97c5ceb) รายงานเต็มและตัวเลข: HANDOFF ของ Studio "มือถือไปทาง PWA - รายงาน" และ
`docs/web.md` "งานถัดไป เรียงตามลำดับ" เจ้านาย 2026-12-10: "ให้มันหาไป และรายงานไปที่ studio จะได้ รู้ว่าต้องทำอย่างไร ต่อไป"

ที่เหลือ เรียงตามลำดับ:
1. เปิด `examples/devicepage` บน HTTPS ใน iPhone, iPad, Android และ Chrome/Edge บน Windows จริง: ปุ่มติดตั้ง/แถบบอกวิธี ติดตั้งได้จริง
   ค่าของ "ข้อมูลเครื่อง" ตรงกับเครื่อง (หรือ "ไม่ทราบ") ขนาดจอตรงกับ Device Preview (ยืนยันตัวคูณ ×2/×3 ของ Apple ที่ยังเป็นความรู้) จดใน docs/web.md
2. รันบน Phai OS (VM Alpine-Phai) แล้วจดค่า
3. phai-app ส่งขนาดจอ สัมผัส ธีมมืด ลดภาพเคลื่อนไหว การถูกดู ให้ phai-ui-os (Phai OS ตอนนี้ "ไม่ทราบ")
4. ช่อง install ในหน้าต่าง Web App (PWA)... ของ Studio
5. Device Preview แสดงแถบติดตั้งและ safe area ของ iPhone
6. ขนาดแท็บเล็ต Android 800×1280 ตรวจกับเอกสารผู้ผลิต (เอกสาร Android ที่อ่านมีแค่เส้นแบ่งชั้นขนาด ไม่มีขนาดอุปกรณ์)

เสร็จเมื่อ: ตาม "เสร็จเมื่อ" ของคำขอเดิม (PWA ตัวอย่างติดตั้งได้ด้วยปุ่มของเราบน Android และ Windows และด้วยภาพวิธีกดบน iPhone จริง, ค่าทุกตัวตรงกับเครื่อง
บนสี่ที่, ฟอร์มตัวอย่างหน้าตาเดียวกับ Device Preview บนมือถือ iPad แท็บเล็ตจริง)

ทำไมยังไม่เสร็จ: ข้อ 1-2 ต้องมีเครื่องจริงและ HTTPS (เบราว์เซอร์ในแอป Claude ไม่ลง service worker, Claude in Chrome ยังไม่เชื่อมต่อ); ข้อ 3 เป็นงานใน phai-os

### จาก phai-browser: phai-app รับ event ของระบบให้ครบทุกตัว ทั้ง Windows และ Linux, 2026-12-10

**ทางที่เจ้านายเลือก 2026-12-10** ("น่าจะรวมกันได้ ชื่อ phai-ui และไปบอก ลูกๆ ด้วย"): phai-app รวมเข้า phai-ui เป็นชั้นหน้าต่างและ event
ชั้นเดียว รายการเดียว แผน ม0-ม6: `docs/phai-ui-merge.md` ระหว่างย้าย ไม่เพิ่ม event ใน phai-app (เติมลงรายการแทน)

เจ้านาย 2026-12-10: "ไอพวก function ต่างๆ บน windows phai browser ตอบรับหมดไหมเนี๊ยะ?", "มันต้องได้ ทุกอย่าง ทุก ฟังก์ชั่นใน windows",
"เพราะอะไรเราถึงไม่ได้ event ของ windows มาทั้งหมด?", "เขียนไปบอก phai studio หน่อยว่า ทำให้ได้ event ให้ครบๆ ทั้งหมด ทั้ง linux และ windows"

**ทำไมขาด:** โปรแกรมของ Studio ไม่ใช้ control ของระบบ (EDIT, BUTTON, เมนู Win32, GTK) แต่วาดทุกอย่างเองด้วย phai-surface
เพื่อหน้าตาเดียวทุกที่ ของที่ control ของระบบให้ฟรี (คลิกขวาในช่องพิมพ์, IME, Narrator/Orca, สัมผัส, ลากวาง, ปุ่มสื่อ...) จึงต้องมีใน
phai-app ทุกอย่าง แต่ phai-app (`phai-os/crates/phai-app`: `win.rs` Windows, `wl.rs` Wayland) โตทีละข้อความตามที่มีคนเจอ
ไม่เคยไล่เทียบกับรายการทั้งหมดของระบบ: ข้อความที่ไม่ได้เขียนรับก็หายเงียบ (`DefWindowProc`) เช่นที่เจอวันนี้: ปุ่มข้างของเมาส์,
ลากไฟล์มาวาง, Snap layouts, ปุ่มสื่อ, คลิกขวาในช่องพิมพ์, ความคืบหน้าบน taskbar, การแจ้งเตือน, jump list (session ของ phai-browser
ทำแล้วใน batch 1-3: phai-os ec5cf50, 3e3e24c และของเดิมใน 9f120e4; เขียนไว้ใน docs/phaiform.md แล้ว)

**ขอ:** ทำจากรายการ ไม่ใช่ตามที่เจอ
1. เขียน `phai-os/crates/phai-app/docs/events.md`: ทุกอย่างที่ระบบให้โปรแกรม แต่ละแถวบอก ทำแล้ว / ยังไม่ทำ / ไม่ทำเพราะ...
   และ Program/Ev ตัวไหนรับ
   - Windows: ข้อความ WM_* ทั้งหมดที่โปรแกรมหน้าต่างควรรับ (เมาส์ แป้นพิมพ์ IME/WM_IME_*, WM_POINTER สัมผัสและปากกา, WM_GESTURE,
     DPI, ธีม, พลังงาน/ปิดเครื่อง WM_QUERYENDSESSION, WM_POWERBROADCAST, การ์ดจอ/จอที่เปลี่ยน WM_DISPLAYCHANGE, WM_DEVICECHANGE,
     WM_GETOBJECT/UI Automation, WM_CLIPBOARDUPDATE, WM_COPYDATA ...) และความสามารถของ shell (taskbar, jump list, การแจ้งเตือน,
     ลากวางทั้งเข้าและออก IDropTarget/IDropSource, เลือกไฟล์ IFileDialog, พิมพ์, แชร์ ...)
   - Linux (Wayland): ทุก protocol ที่ใช้ได้และ event ของมัน (wl_pointer axis/frame/axis_value120, wl_touch, wl_keyboard repeat_info,
     text-input-v3 IME, pointer-gestures, tablet-v2, data-device ลากวางและคลิปบอร์ด, primary-selection, xdg-decoration,
     fractional-scale, xdg-activation, idle-inhibit, cursor-shape, xdg-desktop-portal: เลือกไฟล์ การแจ้งเตือน ธีม; AT-SPI สำหรับ Orca)
2. ไล่ทำทุกแถวที่ "ยังไม่ทำ" ให้ได้ทั้งสองระบบ ด้วยชื่อเดียวกันใน Program/Ev (โปรแกรมเขียนครั้งเดียว) พร้อมทดสอบ
3. Studio ใช้รายการนี้: แสดงในคู่มือว่า control แต่ละตัวรับอะไรได้ และ `phai-studio check` บอกเมื่อ phai-app มี event ใหม่ที่ฟอร์มยังไม่ใช้

ของที่มีแล้วให้ดู: `phai-app/src/win.rs` (proc_ และลูป), `wl.rs`, `taskbar.rs`, `touch.rs` (สัมผัส: แตะ ลาก เหวี่ยง กดค้าง หนีบ;
กำลังเชื่อมกับ WM_POINTER โดย session ของ phai-browser), docs/phaiform.md หัวข้อ input ของ phai-app

ความคืบหน้า 2026-12-10 (session ของ phai-browser, เจ้านาย: "ถ้าแก้แล้ว ก็ push เองเลย"): ข้อ 1 ทำแล้ว `phai-app/docs/events.md`
(phai-os, ทุกแถวของสองระบบ ทำแล้ว/ยัง/ไม่ทำ และลำดับที่เหลือ); ข้อ 2 ฝั่ง Windows ทำแล้ว: ปิดเครื่องแล้วบันทึกก่อน, focus กลับ, จอถูกถอด,
IME เปิดที่ช่องพิมพ์, จอสัมผัส; ที่เหลือตามลำดับใน events.md

เสร็จเมื่อ: events.md ครบทั้งสองระบบ ทุกแถวเป็น "ทำแล้ว" หรือมีเหตุผลที่เจ้านายรับ; เบราว์เซอร์ไผ่ทำได้ทุกอย่างที่ Chrome ทำบน Windows และ Linux

ทำไม session ของ phai-browser ไม่ทำเองทั้งหมด: งานใหญ่ทั้งสองระบบ (Wayland ทดสอบบน VM Alpine-Phai ที่ใช้ร่วมกับ phai-os) และเป็นทิศทางของ
phai-app ทั้งก้อน เจ้านายสั่งให้แจ้ง Studio; ฝั่ง Windows session ของ phai-browser ทำต่อไปทีละชุด (ตอนนี้: สัมผัส แล้ว Narrator)

### จาก phai-database-studio: Publish ใช้ชื่อที่คนเห็นแยกจากชื่อโฟลเดอร์ และใส่ข้อมูลรุ่นในไฟล์, 2026-12-16

- **ใครขอ:** session ของ phai-sql ที่ทำรุ่น 1.1.0 ของ สตูดิโอฐานข้อมูลไผ่ · Phai DB Studio (เจ้านาย 2026-12-16: "เปลี่ยนชื่อเป็นชื่อไทยด้วย")
- **อะไร:** `phai_pack::Manifest` มี `title` (ชื่อที่คนเห็นใน Start menu และหน้าติดตั้ง) แยกจาก `name` (โฟลเดอร์และ registry)
  อยู่แล้ว แต่ Publish (`apps/studio/src/main.rs`, `fn publish`) ไม่อ่าน `title=` จาก `phai-publish.txt` และไม่ถาม
  จึงตั้งชื่อไทยใน Start menu ไม่ได้ ถ้าไม่เปลี่ยน `name` ด้วย ซึ่งจะทำให้รุ่นใหม่ลงโฟลเดอร์ใหม่ข้างรุ่นเดิม
  ข้อสอง (พบตั้งแต่ 1.0.0): ตัวติดตั้งมีข้อมูลรุ่นของ Windows เป็นของ Phai Studio เอง ("Phai Studio", 0.2.x) และโปรแกรมที่
  build ไม่มีเลย ควรเป็นชื่อ รุ่น และ LegalCopyright ของโปรแกรม (กฎลายเซ็นของเจ้านาย 2026-12-12)
- **ทำไม:** มติ 2026-12-10 ให้ชื่อไทยขึ้นก่อนทุกที่ที่แสดงชื่อ รวมทั้ง Start menu และตัวติดตั้ง
- **ของที่ทำเองแล้ว:** phai-database-studio 1.1.0 ใช้ชื่อไทยในหน้าต่าง About เว็บ และ README ส่วน `phai-publish.txt` ยัง `name=Phai Database Studio`
- **ข้อสาม (เจ้านาย 2026-12-16: "หรือจะมีอีก version ที่ ไม่รวม C++"):** Publish ทำตัวติดตั้งแบบเบาได้ด้วย คือเฉพาะโปรแกรม
  ไม่พก Phai Web Runtime (ที่มี Visual C++ ข้างใน) เช่น `runtime=0` ใน phai-publish.txt หรือตัวติดตั้งสองไฟล์ในครั้งเดียว
  (`-setup.exe` ครบชุด, `-setup-lite.exe` เบา: ชื่อไม่ลงท้าย `-setup.exe` ให้ phai-update เลือกแบบครบชุดเสมอ)
  1.1.0 ทำด้วยมือ: รัน phai-studio.exe สำเนาจากโฟลเดอร์ที่ไม่มี runtime อยู่ใกล้ (`web_runtime_setup` หาไม่เจอ) ได้ 21.8 MB เทียบ 125.6 MB
- **เสร็จเมื่อ:** `title=` ใน phai-publish.txt (และช่องในหน้าต่าง Publish) ไปถึง `Manifest::title`; ตัวติดตั้งและโปรแกรมมีข้อมูลรุ่นของโปรแกรมเอง มีเทสต์
- **ทำไมไม่ทำเอง:** `apps/studio/src/main.rs` มีงานของ session อื่นแก้ค้างไว้ ยังไม่ commit (2026-12-16)

### จาก phai-phs: ตัวติดตั้งของโปรแกรมบรรทัดคำสั่ง (PATH, Start menu ที่เปิดเอกสาร), 2026-12-17

- **ใครขอ:** session ของ Studio ที่ทำงานใน phai-phs (sub-agent) ทำชุดติดตั้ง ภาษาไผ่ · PHS 0.3.0 (เจ้านาย 2026-12-17: "commit แล้วทำติดตั้งเลย",
  "เอาเป็น เวอร์ชั่นใหม่ไปเลย")
- **อะไร:** `phai_pack::Manifest` และ `apps/setup` ทำตัวติดตั้งของโปรแกรมที่ไม่มีหน้าต่างได้:
  1. `path=1`: เพิ่มโฟลเดอร์ที่ติดตั้งใน PATH (ทุกคน: `HKLM\...\Environment`, คนเดียว: `HKCU\Environment`, แล้วส่ง `WM_SETTINGCHANGE`)
     และเอาออกตอนถอน เฉพาะรายการที่ตัวเองเพิ่ม
  2. Start menu ที่ชี้ไปเอกสารหรือที่อยู่เว็บ ไม่ใช่ตัวโปรแกรม (`shortcut=ภาษาไผ่ · PHS|https://phai-phs.monrak.net/manual/start`
     หรือไฟล์ในโฟลเดอร์ที่ติดตั้ง) เพราะ `phs.exe` เป็นโปรแกรมบรรทัดคำสั่ง ดับเบิลคลิกแล้วหน้าต่างดำขึ้นแล้วปิด
  3. โฟลเดอร์ `Program Files\PHS` (`folder=PHS` มีแล้ว) และ `/S` ติดตั้งและถอนเงียบ (มีแล้ว) ใช้ทดสอบ
- **ทำไม:** PHS เป็นโปรแกรมของครอบครัวที่ต้องมีตัวติดตั้ง Windows (กฎ "ทุก app build ทั้ง Linux และ Windows") และต้องทำผ่าน Studio
- **ของที่ทำเองแล้ว:** phai-phs `tools/installers.sh` ทำ `phs-0.3.0-windows-x86_64.zip` (phs.exe ที่มี C runtime ในตัว, LICENSE, NOTICE, README)
  ไว้ก่อน; ชุด Linux (`install.sh`) เสร็จแล้ว
- **เสร็จเมื่อ:** phai-phs ทำ `phs-<รุ่น>-windows-x86_64-setup.exe` ด้วย `phai_pack::pack` + `phai-setup.exe` ได้: ติดตั้ง `/S` ลงโฟลเดอร์ชั่วคราว
  `phs --version` จาก PATH ใหม่ได้, ถอนแล้วไม่มีอะไรเหลือ (รวม PATH) มีเทสต์ใน phai-pack
- **ทำไมไม่ทำเอง:** `apps/setup/src/main.rs`, `apps/setup/examples/make_installer.rs` และ `crates/phai-pack/src/lib.rs` มีงานของ session อื่น
  แก้ค้างไว้ ยังไม่ commit (2026-12-17: ตัวติดตั้งที่พก Rust)

### จาก phai-browser: เทสต์ Phai Tunnel ผ่าน PHP 7.4 ตก, 2026-12-18

- **ใครพบ:** session ความปลอดภัยของ phai-browser ระหว่างย้าย `protect` ของ phai-data ไป phai-secret (phai-studio 3cb05f0)
- **อะไร:** `cargo test -p phai-data --lib tunnel::tests::through_php_to_a_server` ตก: `php74: (2006) MySQL server has gone away`
  (php56 ผ่านด้วยข้อความ 2054 ตามที่เทสต์ยอม) phai-sql สะอาดที่ 006a720 และเทสต์นี้ไม่ได้ใช้ `protect` จึงไม่ใช่ผลของ 3cb05f0
- **ทำไม:** Phai Tunnel คือทางที่ Phai Database Studio ใช้ต่อ MySQL บนโฮสต์เว็บ ถ้า PHP 7.4 (ยังมีในโฮสต์จำนวนมาก) ต่อ phai-sql-server ไม่ได้
  ก็อาจต่อ MySQL จริงไม่ได้ด้วย
- **เสร็จเมื่อ:** เทสต์นี้ผ่านกับ PHP ทุกตัวในเครื่อง หรือรู้ว่าเป็นที่ PHP 7.4 ของเครื่องนี้ แล้วเทสต์บอกชัด
- **ทำไมไม่ทำเอง:** อยู่ระหว่าง phai-sql (server) กับ tunnel ของ phai-data ซึ่งเป็นงานของ session phai-sql / Studio และเจ้านายกำลังจะรีบูตเครื่อง

## ทำแล้ว

### 2026-12-13: จาก phai-office ขลุ่ยไผ่ `visible = false` บนฟอร์มที่วาดเอง (session ของ Studio, เจ้านาย: "เริ่มทำทั้งหมดเลย")

ทำแบบที่ `cursor` ทำ ไม่เพิ่มช่องใน `Control` (`_ui.rs` ของโปรเจกต์อื่นจึงไม่ต้องเขียนใหม่ เปลี่ยนเฉพาะฟอร์มที่ใช้ `visible = false`):
Studio เขียน class `start-hidden` (phai-form `surface::classes`), `Form::live()` ของ phai-surface ใส่ control พวกนั้นลง `hidden`
มาตรฐานของธีมรับ `start-hidden` (และ class `app` ของรูปที่ phai-os เพิ่มไว้แต่ยังไม่อยู่ในมาตรฐาน: เทสต์ที่ล้มอยู่ผ่านแล้ว)
ขลุ่ยไผ่ใช้แล้ว: ปุ่มสามตัวของมุมมองการอ่าน `visible = false` ใน khlui.phf, `..FORM.live()`, เลิกใส่เอง (เทสต์ 71 ผ่าน)
พ่วงมา: ฟอร์มที่มีบรรทัดแบบ Windows (CRLF จาก git autocrlf) อ่านเป็นฟอร์มเดิม ไม่มี `\r` ใน `_ui.rs` (`FormFile::parse`)
เทสต์: phai-surface `controls_made_invisible_in_studio_start_hidden`, phai-form `a_form_with_windows_line_ends_is_the_same_form`, surface 11

<details><summary>คำขอเดิม</summary>

#### จาก phai-office ขลุ่ยไผ่: `visible = false` ของ control บนฟอร์มที่วาดเอง (phai-surface), 2026-12-10

- **ตอนนี้:** `visible = false` ใน .phf มีผลเฉพาะฟอร์ม Win32 (phai-form `live.rs`); ฟอร์มที่วาดด้วย phai-surface
  (ทุกโปรแกรมของกอไผ่) ไม่รู้จัก เพราะ `phai_surface::Control` ไม่มีช่องนี้ control ที่ควรซ่อนตั้งแต่ต้นจึงต้องให้โค้ดของ
  โปรแกรมใส่ลง `live.hidden` เอง
- **ของทำมือ:** phai-office `apps/phai-khlui/src/khlui.rs` `READING_ONLY` (ปุ่มก่อนหน้า เมนู ถัดไป ของมุมมองการอ่าน
  ใส่ `live.hidden` ตอนเปิด แล้วเอาออกตอนเข้ามุมมองการอ่าน)
- **ขอ:** `Control::visible` (หรือ `start_hidden`) ใน phai-surface, codegen ของ surface เขียนจาก .phf, `Live` ที่สร้างจากฟอร์ม
  ใส่ id พวกนั้นลง `hidden` เอง
- **เสร็จเมื่อ:** ปุ่มที่ `visible = false` ไม่ขึ้นบนฟอร์มที่วาดเอง จนโปรแกรมเอาออกจาก `live.hidden`; ขลุ่ยไผ่เลิกใส่เอง
- **ทำไมไม่ทำเอง:** เพิ่มช่องใน `Control` ทำให้ `_ui.rs` ของทุกโปรเจกต์ต้องเขียนใหม่ (การตรวจของ Studio จะเตือนทุกฟอร์ม)
  ควรให้ session ของ Studio ทำพร้อม --gen ทุกโปรเจกต์ในคราวเดียว


</details>

### 2026-12-10: จาก phai-saphan มือถือไปทาง PWA ปุ่มติดตั้งตามเครื่อง และ "ข้อมูลเครื่อง" ชุดเดียวทุกที่ (session ที่ phai-saphan เปิด ลูกแก้แม่; เจ้านาย: "ไม่ต้องผ่าน App Store หรือ Google Play <<<< ทิ้งพวกมันไว้ข้างหลัง")

รายละเอียดและผลจริงอยู่ใน `docs/web.md` "มือถือไปทาง PWA เป็นทางหลัก"
- **ข้อ 1 ปุ่ม "ติดตั้งแอปนี้"** (`crates/phai-web/src/install.rs`, `INSTALL_JS` ใน `index_html`): Chrome/Edge/Android ด้วย
  `beforeinstallprompt`, iPhone/iPad แถบบอกวิธี (ภาพปุ่มแชร์ > เพิ่มลงหน้าจอโฮม; iPad ที่บอกว่าเป็น Mac ก็นับ), ติดตั้งแล้ว / ใน frame /
  กดไม่ใช่ตอนนี้แล้ว / ไม่มีทาง: ไม่ขึ้น, ไม่ถามซ้ำ; หน้าตาเป็น panel.card, label.heading, button.primary/quiet ของธีม;
  `install = "off"` ปิดได้; โปรแกรมเรียก `device::install()` เองได้
- **ข้อ 2 "ข้อมูลเครื่อง"** `phai_ui::device` (`now`, `on_change`, `rows`, `changes`, `install`, `can_install`) ชุดเดียวบน
  phai-ui (Windows), phai-ui-os (Phai OS) และ phai-web; ค่าไหนไม่ทราบเป็น "ไม่ทราบ"; ไม่มีอะไรระบุตัวคนหรือเครื่อง
- **ข้อ 3** Device Preview: มือถือจอใหญ่ 440×956, iPad mini 756×1158, iPad Pro 11 นิ้ว 834×1210, iPad Pro 13 นิ้ว 1032×1376 (พิกเซลจาก
  หน้า specs ของ Apple ÷ scale; ร่างเดิมในคำขอคือรุ่นก่อน), แท็บเล็ต Android 800×1280 (ร่าง ยังไม่ได้ตรวจ), ชั้นขนาดของ Android ใต้จอ,
  **เพิ่มจอ...** จำใน Cargo.toml `[package.metadata.phai] screens`; property ใหม่ **PhoneOrder** (read/first/last, ตามกรอบที่อยู่) ให้แผงข้าง
  ลงไปอยู่ใต้หน้าบนจอแคบ ฟอร์มชุดเดียว
- **ข้อ 4** หน้าทดสอบ `examples/devicepage` (ฟอร์มของ Studio) + คำสั่งใหม่ `phai-studio web FOLDER`
- **ยังไม่ครบตาม "เสร็จเมื่อ"**: ยังไม่ได้เปิดบน iPhone, iPad, แท็บเล็ตและมือถือ Android จริง และ Chrome/Edge จริงที่ติดตั้งได้
  (เบราว์เซอร์ในแอป Claude ไม่ลง service worker; ทดสอบแถบด้วยเหตุการณ์ที่ส่งเองและหน้าที่ตั้ง userAgent เป็น iPad), Phai OS บน VM;
  Phai OS ยังไม่ทราบจอ สัมผัส ธีม ลดภาพเคลื่อนไหว ปฏิทิน และการถูกดู (รอ phai-app ส่งให้); ขนาดแท็บเล็ต Android ยังไม่ได้ตรวจ

<details><summary>คำขอเดิม</summary>

#### จาก phai-saphan: มือถือไปทาง PWA ปุ่มติดตั้งตามเครื่อง และ "ข้อมูลเครื่อง" ชุดเดียวทุกที่, 2026-12-10

เจ้านาย 2026-12-10 (หลังให้สะพานไผ่หาทางติดตั้งแอป Android และ iOS บน Phai OS): **"โอเค ชูเรื่องนี้ ไปที่ studio
เราไม่จำเป็นต้อง ติดตั้ง andriod หรือ ios app เราจะทำ pwa"** และ **"ไม่ต้องผ่าน App Store หรือ Google Play <<<< ทิ้งพวกมันไว้ข้างหลัง"** ตรงกับที่ตัดสินไว้ใน `docs/ide-research.md` (2026-11-20)
การหาทางที่ทำให้ได้ข้อนี้: phai-saphan `docs/blueprint.md` ข้อ 11 (แอปจาก App Store ใช้นอกเครื่องของ Apple ไม่ได้
แอป Android ได้แค่บางส่วน PWA ของ Studio ไปได้ทั้งสองฝั่งด้วยไฟล์ชุดเดียว คนไม่ต้องเลือก OS)

ทิศทางของเจ้านาย (2026-12-10): **"ฉันมั่นใจว่า pwa จะเป้นเทคโนโลยีต่อไป ถัดจาก app"** และ **"phai studio เองต้องพร้อม รับ
กับจุดนี้ ต้องมี การวาดบน desktop หลายๆ size เหมือนๆ กับ มือถือ ไอแพด แทบเล็ต และรองรับ rust"** PWA จึงเป็นทางหลักของ Studio
ไปมือถือ ไม่ใช่ทางสำรอง

ของที่มีแล้ว: View > Device Preview (Shift+F4, `apps/studio/src/devices.rs`: Phone 390x844, Small phone 360x640,
Tablet 820x1180, Desktop 1280x800 หมุนจอ และเรียงหลายจอพร้อมกัน), Build > สร้างสำหรับเว็บ (PWA) (`docs/web.md`, `crates/phai-web`), เลือกภาษาไทยเมื่อเครื่องตั้งภาษาไทย
ของที่ยังไม่มี (ค้นใน repo แล้ว ไม่มี `beforeinstallprompt` หรือ `display-mode`):

1. **ปุ่ม "ติดตั้งแอปนี้" ภาษาไทยในหน้าเว็บที่ Studio สร้าง**
   - Chrome / Edge / Android: ใช้เหตุการณ์ที่เบราว์เซอร์บอกว่าติดตั้งได้ แล้วขึ้นปุ่มของเราเอง
   - iPhone / iPad (Safari ไม่มีเหตุการณ์นี้): ขึ้นภาพวิธีกด ปุ่มแชร์ > เพิ่มลงหน้าจอโฮม
   - ติดตั้งแล้ว (เปิดแบบ standalone) ไม่ขึ้นอะไรเลย ปิดแล้วไม่ถามซ้ำ (ไม่ยัดเยียด)
   - หน้าตาของปุ่มและภาพวิธีกดออกมาจากฟอร์มหรือธีมของ Studio ไม่เขียนลงในหน้า
2. **"ข้อมูลเครื่อง" (property และ event ชุดเดียวกันทุกที่: Windows, Phai OS, เว็บ/PWA)**
   เวลาและเขตเวลา, ภาษาที่ตั้งไว้ (ลำดับ), รูปแบบท้องถิ่น (พ.ศ., เลขไทย), มีเน็ตไหม + event เมื่อหลุดหรือกลับมา,
   ชนิดเน็ต, แบต (ระดับ กำลังชาร์จ), จอ (ขนาด แนว สัมผัส), ธีมมืด/สว่าง, ลดภาพเคลื่อนไหว, จำนวนแกน CPU, RAM โดยประมาณ,
   พื้นที่เก็บข้อมูลที่ใช้และเหลือ, กำลังถูกดูอยู่หรือถูกสลับไป
   - ค่าที่ที่นั้นอ่านไม่ได้ (เช่นแบตบน iPhone) เป็น "ไม่ทราบ" ไม่เดา โปรแกรมต้องทำงานได้เมื่อไม่ทราบ
   - ไม่มีอะไรที่ระบุตัวคนหรือเครื่อง (เลขเครื่อง บัญชี) ตำแหน่ง กล้อง ไมค์ การแจ้งเตือน ต้องถามคนก่อนเสมอ และไม่อยู่ในชุดนี้
3. **ออกแบบบนเดสก์ท็อปได้ทุกขนาดจอ** (ต่อจาก Device Preview ไม่ทำอันใหม่):
   - เพิ่มจอที่คนใช้จริง: มือถือใหญ่ (430x932), iPad mini (744x1133), iPad Pro (1024x1366), แท็บเล็ต Android (800x1280)
     และขนาดที่คนตั้งเอง (จำไว้ในโปรเจกต์) ค่าทุกขนาดตรวจกับเครื่องจริงก่อนใส่
   - ฟอร์มเดียวจัดตัวเองได้ทุกขนาด (anchor, dock, flow ที่มีแล้ว) และเมื่อจอแคบให้เปลี่ยนการจัดวางได้ (เช่นแผงข้างลงไปอยู่ล่าง)
     ถ้ายังทำไม่ได้ เพิ่มเป็น property ของฟอร์มชุดเดียวทุกที่ ไม่ใช่ฟอร์มแยกต่อขนาด
   - โค้ดของโปรแกรมยังเป็น Rust ตัวเดียวทุกที่ (Windows, Phai OS, PWA ผ่าน WebAssembly) ตามที่ `docs/web.md` ทำอยู่
4. **หน้าทดสอบหนึ่งหน้า** (ฟอร์มของ Studio) แสดงทุกค่าข้างบน เปิดบน iPhone, Android, Windows และ Phai OS แล้วจดผลจริง
   เพราะตารางว่าค่าไหนอ่านได้ที่ไหนยังมาจากความรู้ ไม่ได้ตรวจ (ช่อง iPhone คลาดได้มากที่สุด) และ `docs/ide-research.md`
   "ทดสอบบน Android และ iPhone จริง" ยังไม่มีผล

เสร็จเมื่อ: PWA ของโปรเจกต์ตัวอย่างติดตั้งได้ด้วยปุ่มของเราบน Android และ Windows และด้วยภาพวิธีกดบน iPhone จริง,
ค่าของ "ข้อมูลเครื่อง" ทุกตัวตรงกับเครื่อง (หรือ "ไม่ทราบ") บนสี่ที่, ฟอร์มตัวอย่างดูถูกต้องในทุกขนาดของ Device Preview
และบนมือถือ iPad แท็บเล็ตจริงหน้าตาเดียวกับที่ Studio แสดง จดผลไว้ใน `docs/web.md`

ทำไม session ของ phai-saphan ไม่ทำเอง: เป็นทิศทางใหม่ของ Studio ที่เจ้านายสั่งให้ไปที่ Studio ไม่ใช่สิ่งที่สะพานไผ่ใช้
(สะพานไผ่ไม่มีหน้าเว็บ) และต้องมี iPhone กับ Android จริงในการทดสอบ

</details>

### 2026-12-09: phai-os คำของฟอร์มหลายภาษาด้วยตารางคำ (session ของ phai-os, ลูกแก้แม่; เจ้านาย 2026-12-09: "ตกลงตามร่างตารางคำแปล ทำใน Studio เลย")

- **ตาราง** `<ฟอร์ม>.<ภาษา>.phs` ข้างฟอร์ม บรรทัดละ `กุญแจ = คำ` (กุญแจ `form.Title`, `<id>.Text`, `menu.<เมนู>.<id>`): อ่านด้วย
  `phai_surface::words::parse` (ซ้ำ: ตัวแรก, บรรทัดผิด: บอกเลขบรรทัด, ยาวเกิน 64 KiB / เกิน 100,000 คำ: หยุดและบอก)
- **โค้ดของฟอร์ม** (`phai_form::surface`): ตารางสร้างเข้า `_ui.rs` เรียงตามกุญแจ (หาแบบแบ่งครึ่ง ไม่ช้าลงตามจำนวนคำ) `LANGUAGES`,
  `WORDS_EN`, `words(lang)`, `set_language(&mut live, lang)`, `title_in`, `menu_*_in(table)`, `menu_named_in`; ของเดิม
  `menu_named(name, english)` และ `menu_*_for(english)` ยังใช้ได้; `text_en`/`label_en` ยังอ่านเป็นคำอังกฤษเมื่อตารางไม่มี
- **phai-surface**: `Live::words` + `Live::language` แทน `Live::english` (ตาราง `id`), `Live::english()`, `Live::set_words`;
  ภาษาของโปรแกรม `words::set_language`/`language`; คำของโปรแกรมเอง `words::set_program_words`, `table_from`, `tr(key, ไทย)`
- **Studio**: `phai-studio --words LANG <ฟอร์ม|โฟลเดอร์>` เขียนตารางทั้งไฟล์ (คำไทยเป็นหมายเหตุ คำที่แปลแล้วคงไว้); `check` บอกคำที่ยังไม่แปล
  กุญแจที่ฟอร์มไม่มีแล้ว บรรทัดที่อ่านไม่ได้ และฟอร์มที่ยังไม่มีภาษาที่ฟอร์มอื่นของ crate มี; Designer: View > ฟอร์มเป็นภาษาถัดไป /
  ภาษาของฟอร์มเอง แถบสถานะนับที่ยังไม่แปล ช่องที่คำยาวเกินมีกรอบแดง
- **phai-os**: 17 ฟอร์มมี `.en.phs` ครบ (ยกเว้น snap ที่ session อื่นกำลังทำ) phai-display ตั้งภาษาจาก `language = en` ใน desktop.conf
  ตอนเริ่มและตอนติดตั้ง แต่ละฟอร์มของ phai-display ใช้ภาษานั้น; preview `lang=en`
- **ลูกที่ตามมา**: phai-browser (`set_language`, `live.english()` แทน `live.english = Some(ENGLISH)`), phai-notes, ฟอร์มของ
  phai-office และ phai-browser เขียนใหม่ด้วย `--gen`
- **ยังไม่ครบตาม "เสร็จเมื่อ"**: คำที่โปรแกรมเขียนเองยังเป็นไทย (แถบบนสุด: วันเวลาและ "ไผ่", แผงควบคุม: บรรทัดของแต่ละหน้า,
  ตัวติดตั้งยังใช้ `say(th, en)`): ย้ายไปใช้ `tr` กับ `phai-display.en.phs` เป็นงานถัดไปของ session ของ phai-os; หน้าตารางคำแบบตาราง
  ใน Studio, ย้ายกุญแจตามเมื่อเปลี่ยนชื่อ control, ฟอร์ม Windows, ภาษาขวาไปซ้าย ยังไม่ทำ (docs/phaiform.md "ตารางคำ")

### 2026-12-08: phai-os ข้อ 6 เปลือกเดสก์ท็อปจากฟอร์ม (session ของ Studio, เจ้านาย: "ทุกอย่าง ต้องออกจาก phai studio ทั้งหมด", "ทำแถบบนต่อ", "ทำต่อ")

- **แผงโปรแกรม** `programs.phf` (panel class `launcher`), **แถบบนสุด** `topbar.phf` (class `menubar top`), **dock** `dock.phf`
  (class `dock ghost`) ใน `phai-os/crates/phai-display/src` แต่ละฟอร์มมี `.rs` ของตัวเองบอกสถานะ (`live`) และที่ (`area`, `hit`) main.rs
  คลิก ลาก ล้อ แสงใต้ตัวชี้ผ่าน `FORM`; โค้ดวาดเดิมใน shell.rs ลบแล้ว (phai-os a425f77, b64d522, 45d0092)
- **เวลา**: `shell::When` เป็น `phai_surface::When` (คำไทย พ.ศ.) ตามโซนเวลาของเครื่อง: Studio โต `When::from_unix_in(secs, offset)`
  (ค่าเดิม `from_unix` = UTC+7) phai-display `shell::when(secs)` อ่าน /etc/localtime เหมือนเดิม; `DAYS` `MONTHS` ของ shell.rs เป็นของ
  phai-surface; เทสต์ `time_in_the_machine_s_own_zone`
- Studio โต: `Launcher::text_k`, `Painter::app_icon`, `Painter::shadow`, `menu::Bar`/`BarTab`, `set_bar_icon`, `draw_bar_title`,
  `@icon:accent`, ฟอร์ม Phai สูงได้ตั้งแต่ 16, dock `ghost`, `Painter::app_icon_lit`, `dock::first_letter`, `dock::slot`, `When::from_unix_in`
- หลักฐาน: ภาพ preview ก่อน/หลังแต่ละชิ้น (HANDOFF ของ Studio และ phai-os desktop/HANDOFF.md) phai-display 80 เทสต์
  `cargo check --target x86_64-unknown-linux-musl` ผ่าน **ยังไม่ได้รันบน VM (Alpine-Phai)**

### 2026-12-08: phai-os ข้อ 3 ไอคอนชุดของไผ่ (session ของ Studio, เจ้านาย: "เริ่มข้อ 3 เลย")

- **วาดหรือแก้ไอคอนใน Studio: Project > ไอคอน...** (`apps/studio/src/iconedit.rs`) ซ้ายเป็นไอคอนของโปรเจกต์ (โฟลเดอร์ที่ `.phj`
  บอก) ชื่อกับชื่อไทย ปุ่มไอคอนใหม่; กลางเป็นตาราง 24 หน่วย (หรือ 16 สำหรับไฟล์ 16 px โดยมีภาพ 24 จางๆ อยู่ข้างหลังให้วาดตาม)
  ขอบที่สไตล์เว้นไว้เป็นเส้นเข้มกว่า เครื่องมือ เส้น (ลาก) เส้นต่อกัน (คลิกทีละจุด คลิกจุดสุดท้ายซ้ำ คลิกขวา หรือ Enter
  จบ) กรอบ (ลาก มุมมน 2 เมื่อใหญ่พอ) วงกลม (ลากจากจุดกลาง) ลงจุดทีละหน่วย (Shift ทีละครึ่ง) Escape ยกเลิก
  แต่ละรูปเป็นหนึ่งบรรทัดของ SVG; ขวาเป็น SVG ให้เขียนเองได้ ใต้นั้นภาพที่ 16 24 32 48 px บนพื้นสว่างและมืด และคำของ
  ตัวตรวจ phai-icon บอกเป็นบรรทัด; **บันทึกได้เฉพาะเมื่อตัวตรวจผ่าน** และ viewBox ตรงกับขนาดที่เลือก เขียน `ชื่อ.svg` หรือ
  `16/ชื่อ.svg` กับชื่อไทยลง `names.txt` (บรรทัดอื่นคงเดิม) SVG คือไอคอน ตารางแค่เพิ่มบรรทัด สองอย่างจึงไม่มีวันต่างกัน
- **เลือกไอคอนชุดนี้ให้ปุ่มและเมนู:** ปุ่ม รูป แท็บของฟอร์ม Phai เลือกได้แล้ว (2026-12-04) ข้อนี้เพิ่ม**เมนู**: หน้าออกแบบเมนูของฟอร์ม
  Phai ช่องรูปเป็นรายการไอคอนของโปรเจกต์ "ชื่อ — ชื่อไทย" (พิมพ์ชื่อเองก็ได้ ชื่อที่ไม่มีบอกว่าใช้อะไรได้) และวาดไอคอนในเมนู
  ด้วยไฟล์ 16 px อย่างที่ Phai OS วาด (เดิมช่องนี้รับแต่ชื่อ glyph ของ Windows เช่น SAVE ไอคอนของไผ่ไม่ขึ้น);
  phai-ui `dialogs::Field::Choice` (ช่องเลือกที่พิมพ์ได้ใน `ask_fields`) เพิ่มให้ทุกโปรแกรม
- **ถ้า...:** ชื่อผิด (ตัวใหญ่ ไทย ช่องว่าง ลงท้าย `-16`) ไม่บันทึก; ชื่อซ้ำกับไอคอนที่มีถามก่อนวาดทับ; ยังไม่บันทึกแล้วเปลี่ยนไอคอน
  เปลี่ยนขนาด ปิด หรือกดไอคอนใหม่ ถามก่อน; ไฟล์ที่เขียนเองนอก Studio และตัวตรวจไม่ผ่านก็เปิดได้ บอกบรรทัด; CR LF ของช่อง Windows
  บันทึกเป็นบรรทัดธรรมดา; พิมพ์เร็ววาดใหม่ 150 ms หลังหยุดพิมพ์ ไม่ใช่ทุกตัวอักษร; เมาส์ถูกแย่งกลางการลาก (หน้าต่างอื่นขึ้นมา)
  ไม่เหลือรูปค้าง; คลิกนอกตารางเล็กน้อยลงที่ขอบ; ไอคอนที่มีแค่ 16 px ก็อยู่ในรายการ; โปรเจกต์ที่ไม่มี `.phj` บอกให้เปิดโปรเจกต์ก่อน;
  ไม่มีปุ่มลบไอคอน (ลบไฟล์เองเมื่อแน่ใจ)
- **หลักฐาน:** เทสต์ `every_tool_draws_what_the_checker_passes` (ทุกเครื่องมือบนตาราง 24 และ 16 ตัวตรวจผ่าน เอาออกทีละรูปจนกลับเป็นแบบตั้งต้น)
  `an_icon_is_saved_only_when_the_checker_passes` `the_grid_snaps_and_numbers_are_short` `icon_names`
  `the_grid_is_drawn_where_the_mouse_lands` `a_menu_icon_is_chosen_by_its_thai_name_and_kept_by_its_name`; เทสต์ที่เปิดหน้าต่างจริง
  `the_mouse_draws_and_save_writes_it` (อีก thread ส่งเมาส์เข้าไปแบบคน: ลากเส้น ลากกรอบ 6.2,5.9 ลงที่ 6,6 วงกลม คลิกเส้นต่อแล้วเอาออก
  Escape กลางการลาก บันทึก ปิด แล้วไฟล์คือที่วาดพร้อมชื่อไทย) เทสต์นี้จับบั๊กได้หนึ่งตัวก่อน commit: ปล่อยเมาส์ (`ReleaseCapture`)
  ส่ง `WM_CAPTURECHANGED` ทันทีและทิ้งรูปที่ลาก จึงย้ายให้จบการลากก่อนปล่อยเมาส์; ภาพจาก Studio จริง (`--command 3392` บนโปรเจกต์ลอง
  ที่มีไอคอนของ phai-os) และหน้าออกแบบเมนูของฟอร์ม Phai (`--menus`) ที่วาดไอคอน เพิ่ม นาฬิกา ดิสก์ ลบ
- **ที่เหลือ:** ฟอร์ม Windows (phai-ui) ปุ่มและเมนูยังใช้ glyph ของฟอนต์ ไม่ใช่ SVG ของไผ่ (ต้องให้ phai-ui วาดด้วย phai-icon: ข้อเสนอถัดไป);
  เส้นโค้ง (`path d`) วาดด้วยเมาส์ยังไม่ได้ เขียนเป็นข้อความได้; กฎ 16 px "เส้นทับพิกเซลเต็ม" ตัวตรวจยังไม่ตรวจ (ตารางลงจุดทีละหน่วยช่วยไว้)

### 2026-12-08: buffer - วาดใหม่เฉพาะส่วนที่เปลี่ยน (คำขอของ phai-office ใบไผ่; session ของ Studio ทำ, เจ้านาย: "ทำ buffer ต่อเลย")

- **ทำแล้ว (phai-os 17dd14a):** `phai-app/src/buffer.rs` ทุกภาพเดินคำสั่งวาดก่อนโดยไม่วาด (ทุก control ทุกชนิด `prog.paint`
  `paint_part` เมนู กล่องโต้ตอบ ปุ่มของหน้าต่าง) แล้ว hash ลงช่องละ 32 พิกเซลตามลำดับ ช่องที่ hash เท่าภาพก่อนไม่แตะ
  ที่เปลี่ยนรวมเป็นไม่เกิน 12 กรอบที่ไม่ทับกัน วาดในการเดินรอบเดียว (`Canvas::band`) แล้วเอาขึ้นจอเฉพาะกรอบนั้น
  (Windows `blit_parts`, Wayland เขียนเฉพาะแถวที่ buffer นั้นยังขาดตามอายุของมัน + `damage_buffer`) control ทุกตัวได้
  ไปด้วยเอง ไม่ต้องทำทีละตัว (เจ้านาย: "พวก control ตัวอื่นๆ จะต้องทำ buffer ด้วยไหม" "จัดให้ด้วย")
- **ถ้า... ทั้งสิบข้อ:** spring หลายตัว + glow, caret, `prog.paint` (โปรแกรมไม่ต้องบอกอะไร คำสั่งวาดของมันถูกเดินด้วย),
  พื้นโปร่ง (ทุกกรอบวาดจากพื้นขึ้นมา), เมนูเปิด/ปิด, ขนาด/DPI/ธีม/พื้น/ขนาดตัวอักษรของเดสก์ท็อป/แบบอักษร = ทั้งหน้าต่าง
  (WM_PAINT ด้วย, ระหว่าง Windows จับหน้าต่างไว้ blit ทั้งภาพ), เลื่อน = ทั้งพื้นที่ที่เลื่อน, control ซ้อน (hash ของทุก
  คำสั่งที่แตะช่อง), `prog.present_part` + buffer age ของ Wayland, หยดน้ำ (`water` อ่านภาพข้างใต้) วาดทั้งหยดพร้อมที่มันอ่าน,
  เปลี่ยนเกิน 60 % วาดทั้งหน้าต่าง, ช่องมีจำกัดตามขนาดหน้าต่าง และไม่เก็บอะไรนอกจาก hash ของภาพก่อน
- **หลักฐาน:** เทสต์สุ่ม `the_buffer_is_the_whole_window_drawn_at_every_step` 600 ขั้นเท่ากับวาดทั้งหน้าต่างทุกพิกเซลทุกขั้น;
  ใบไผ่ 2000 x 1130 ที่ 150 % (phai-office 1389817 `the_buffer_draws_only_what_changed`, ทุกภาพเท่ากันทุกพิกเซล): เมาส์ไล่
  ribbon 2.6 -> 1.3 ms วาด 0.9 % ของพิกเซล, caret กะพริบ 2.0 -> 0.8 ms วาด 0.1 %; เอาขึ้นหน้าต่างทั้งภาพ 0.6-0.8 ms
  เทียบสองปุ่มของ ribbon 0.04-0.08 ms (อ่านพิกเซลกลับจากหน้าต่างจริงแล้วถูกที่)
- **ที่เหลือ:** การเดินคำสั่งเป็นเวลาส่วนใหญ่ของภาพแล้ว (0.5-0.9 ms: ถาม closure ของสี่เหลี่ยมมุมมนทุกพิกเซลทุกภาพ),
  ภาพที่โปรแกรมวาดต้องขึ้นกับสถานะของมันเท่านั้น (วาดสองครั้งต่อภาพ), ยังไม่ได้รันบน Phai Desktop จริง (เช็กคอมไพล์
  Linux แล้ว), ลากหน้าต่างให้เจ้านายลองด้วยมือ

### 2026-12-08: แท็บ ribbon ตามบริบท (คำขอของ phai-office ใบไผ่; session ของ phai-office ทำเอง ตามข้อ 5)

1. `ribbon.rs`: `[ชื่อ | context:id]` / `[ชื่อ | context]`; `Spec::visible`, `State::contexts`/`back`, `State::set_contexts` (ซ่อน/โผล่/เลือกเมื่อโผล่ครั้งแรก/
   กลับแท็บเดิมเมื่อหาย); วาดคำสี accent + แถบสีเหนือแท็บตามบริบท; แถวแท็บแคบ: แท็บหดก่อน แล้วแท็บธรรมดาที่ไม่ได้เลือกหลุดจากขวา แล้วแบ่งเท่ากัน (ไม่ต่ำกว่า 24px)
   ไม่วางแท็บที่ไม่เหลือที่ (ไม่มีอะไรให้คลิกนอกหน้าต่าง) เทสต์ `a_contextual_tab_is_hidden_until_the_program_shows_it`,
   `a_row_of_many_contextual_tabs_fits_a_narrow_window`; docs/phaiform.md หัวข้อริบบอน. ใช้แล้วใน phai-office ใบไผ่

### 2026-12-06 ค่ำ: โปรเจกต์ลูกค้า ข้อ 1-2 (หน้าจอลมของลานจอดเฮลิคอปเตอร์)

1. **ชื่อเส้นของกราฟแปลเป็นไทย**: แถวแรกของ `items` แปลทีละชื่อ บน Windows (codegen), เว็บ (web.rs) และหน้าออกแบบ
   (live.rs) ผ่าน `set_data_heads` ใหม่ (phai-ui, phai-web; `phai_chart::Data::with_heads`); `TEXTS` มีทีละชื่อ ไม่ใช่ทั้งบรรทัด
   เทสต์ `a_charts_series_names_are_translated_one_by_one`. **โปรเจกต์ที่ขอต้องทำ**: ให้ Studio เขียน `main_window_ui.rs` ใหม่
   (เปิดฟอร์มใน Studio แล้วบันทึก หรือ `phai-studio --gen`) แล้วใส่คำแปลของ "Time" "Wind 1" "Wind 1 2-minute mean" ใน text.rs
2. **`compass` และ `windrose` ใน phai-chart** (`crates/phai-chart/src/dial.rs`): ตามข้อ "เสร็จเมื่อ" ครบ property ใหม่
   `sectors` `speed_bins` `calm` `directions` (Properties มีคำอธิบายไทย), `Surface::big_text` ตัวเลขใหญ่กลางหน้าปัด (GDI และ canvas)
   เทสต์ 5 ข้อใน `dial::tests` (359/001 ช่องเดียว, ไม่มีค่าไม่มีเข็ม, กลมเมื่อย่อขยาย, หนึ่งวันทุกวินาที 86,400 แถว) ภาพในหน้าออกแบบตรวจด้วยตาแล้ว
   หน้าปัดยังไม่มีทิศรองมีแค่ N E S W (คำขอบอก N E S W); ตัวอักษรทิศต้องมีคำแปล "N" "E" "S" "W" "Calm" ในตารางของโปรแกรม
3. **ที่คำขอยังไม่ได้บอก** (เจ้านายส่งภาพหน้าจอเดิม 2026-12-06: "จะมีอีก มันบอกมาไม่หมด"):
   wind rose แบบหน้าจอเดิม (`speed_bins = "beaufort"`, คำอธิบายแนวตั้งขวา, สีไล่ตามความเร็ว) และกราฟ `windsock` ลานจอดกับถุงลม
   (`heading` หมุนตัว H) เทสต์ `beaufort_bands_and_their_colours`, `a_wind_sock_blows_downwind`; ภาพในหน้าออกแบบตรวจแล้ว
   ยังไม่เห็นในภาพเดิม: หน้า WIND HISTORY และ MET HISTORY (แท็บที่สามและสี่) ถ้ามีอะไรที่ Studio ยังทำไม่ได้ โปรเจกต์ที่ขอเขียนมาเพิ่ม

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
