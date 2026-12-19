# phs_blueprint: ส่วนของ Studio ในภาษาไผ่ (PHS)

> เล่มนี้คือแบบของส่วนที่เป็นของ Studio: โปรเจกต์เว็บใน Studio (เว็บไซต์ไผ่, เว็บฟอร์มไผ่), F5 เปิดเว็บด้วย Phai Web Runtime,
> ตัวเขียนหน้า `.phs` จากฟอร์ม `.phf`, ฝั่ง Studio ของตัวต่อฐานข้อมูล (phai-data) และทางเข้าตัวแปลงจากเมนูของ Studio
> **ตัวภาษา ตัวรัน ชั้นเข้ากันได้ และการแปลง PHP เป็นของ phai-phs:** `phai-phs/docs/blueprint.md` (ภาษาและตัวรัน) และ
> `phai-phs/docs/convert-blueprint.md` (การแปลง) เล่มนี้ไม่เขียนซ้ำ ลิงก์ไปเท่านั้น
> การตัดสินใจพร้อมวันที่อยู่ใน [decisions.md](decisions.md) สถานะอยู่ใน HANDOFF.md แบบของทั้งตระกูล: [blueprints.md](blueprints.md)
>
> **หลักของแบบ:**
> - `.phs` ที่ Studio เขียนจากฟอร์มมีหัวไฟล์บอกไว้ ห้ามแก้เอง (เหมือน `_ui.rs`) ส่วนหน้า `.phs` ที่คนเขียนเองก็มีได้
> - ของแบบ PHP (include ที่คำนวณ, serialize, Reflection, regex ที่ backtrack, proc_open) อยู่ในชั้นเข้ากันได้ของ phai-phs ที่เปิดเองรายเว็บเท่านั้น
>   (phai-phs blueprint ข้อ 5.3)
> - ไม่มี AI ใน PHS และในเว็บที่ Studio สร้าง
> - รหัสระยะของเล่มนี้ขึ้นต้นด้วย `Studio-พ` รหัสของ phai-phs ขึ้นต้นด้วย `PHS-`

## 1. ภาพที่ได้เมื่อเสร็จ

คนเปิด Studio, File > New Project > **เว็บฟอร์มไผ่** ลากปุ่ม ช่อง ตาราง ลงฟอร์มเหมือนทำโปรแกรม Windows ผูกตารางกับ
phai-sql ในหน้าต่าง Properties เขียนโค้ดตอบปุ่มใน `x.rs` เป็น Rust แล้ว **กด F5**: Studio รัน `phs dev` และเปิดเว็บใน
หน้าต่างของ Phai Web Runtime ไม่ต้องมีเบราว์เซอร์ของใคร แก้แล้วบันทึก หน้านั้นโหลดใหม่เอง
เว็บ PHP เดิมของคน: **File > Import > เว็บ PHP...** Studio เปิดตัวแปลงของ phai-phs ได้โปรเจกต์ภาษาไผ่ที่บอกบรรทัดที่แปลงเองไม่ได้

## 2. ระยะ (เรียงตามที่ระยะถัดไปต้องใช้)

### Studio-พ1 F5 เปิดเว็บในหน้าต่างของ Phai Web Runtime

- **ภาษาของโปรเจกต์อยู่ใน `.phj` (`language`):** New Project ให้เลือกภาษาก่อน (Rust, ภาษาไผ่) แล้วเลือกชนิดโปรเจกต์
  เว็บไซต์ไผ่ (`[package.metadata.phs]`) สร้างด้วย `phs new`
- **F5 / Ctrl+F5:** Studio รัน `phs dev` แล้ว `run_site` เปิด `phai-webapp.exe URL --title ชื่อเว็บ --icon` เมื่อ `phai-webapp.exe` อยู่ข้าง Studio
  และ Runtime อยู่ในเครื่อง (`phai_webview_runtime()`); ความผิดของ `.phs` ขึ้นใน Error List
- **เว็บฟอร์มแบบ WebAssembly (PWA):** Build > Run as App, Publish ไปที่ Publish Web App ตามเดิม (docs/web.md)
- **หยุด (Shift+F5) ปิดหน้าต่างนั้นด้วย:** Studio เก็บ `Child` ของ phai-webapp ไว้ หยุดแล้ว kill,
  Restart (Ctrl+Shift+F5) ปิดตัวเก่าก่อนเปิดตัวใหม่ ไม่ให้หน้าต่างซ้อนกันทุกครั้งที่กด F5
- **บันทึกแล้วหน้าโหลดใหม่:** phs dev build ใหม่เอง และหน้าของ phs dev โหลดตัวเองเมื่อ build เสร็จ ไม่ต้องสั่งจาก Runtime
- **ถ้า...**
  - ไม่มี Runtime ในเครื่อง: บอกครั้งเดียวว่าติดตั้งจาก `PhaiWebRuntime-<รุ่น>-setup.exe` แล้วเปิดเบราว์เซอร์ของเครื่องแทน
    (ไม่ทิ้งคนไว้กับหน้าจอว่าง) และมีตัวเลือก Options > "เปิดเว็บด้วยเบราว์เซอร์ของเครื่อง" สำหรับคนที่อยากลองกับเบราว์เซอร์อื่น
  - ไม่มี `phai-webapp.exe` (Studio รุ่นพกพา): เหมือนข้างบน
  - Runtime ล่ม หรือคนปิดหน้าต่างเอง: phs dev ยังรันอยู่ F5 อีกครั้งเปิดหน้าต่างใหม่ ไม่ start phs ซ้ำ
  - พอร์ตชน: `phs::free_address()`
  - Studio ปิดก่อน: ปิด phs และหน้าต่างด้วย (ไม่เหลือ process ค้าง)
  - โปรเจกต์ไม่มีอะไรให้รันบนเว็บ: บอก ไม่ build เปล่า
- **ทดสอบ:** เทสต์จริง: สร้างเว็บ, F5, รอจนหน้าต่าง phai-webapp ขึ้นและ Runtime ส่งภาพแรก, แก้แล้วหน้าโหลดใหม่,
  Shift+F5 แล้วไม่มี process เหลือ (ignored: ต้องมี Runtime)

### Studio-พ2 ฐานข้อมูลของเว็บ: ฝั่ง phai-data

ทางมาตรฐานของเว็บคือ `phs-db` บน phai-data (phai-phs blueprint PHS-ล1) ไม่เขียนตัวต่อที่สอง ส่วนที่อยู่ใน Studio (phai-data) คือ:

- **`Session`:** การเชื่อมต่อที่ค้างไว้ ลองก่อนใช้เมื่อว่างเกิน 30 วินาที เปิดใหม่เองเมื่อหลุด ไม่ส่งคำสั่งซ้ำ ทิ้งธุรกรรมที่ค้างเมื่อปิด
  แบบเดิมของ Studio (`Connection` เปิดและปิดทุกครั้ง) ไม่เปลี่ยน
- **`Connection::from_url`** อ่านที่อยู่แบบ `mysql://...`, `postgres://...`, ไฟล์ `.phdb`
- **SSH เป็น feature `ssh`:** `net::set_ssh` ให้โปรแกรมให้ SSH ของตัวเอง (phai-ssh ของ phai-os) ที่อยู่รับ `?ssh=user@host&ssh_key_file=...`
- **หนึ่งคำขอเขียนลงสายครั้งเดียว:** MySQL ไม่แยกหัว 4 ไบต์กับเนื้อ, `COM_STMT_CLOSE` (ไม่มีคำตอบ) ไปพร้อมคำสั่งถัดไป, PostgreSQL
  ส่ง Parse/Bind/Describe/Execute/Sync ในครั้งเดียว (ผ่าน SSH หลายท่อนไปรอ delayed ACK ของ Linux)
- **อ่านทีละแถว:** `Session::each`: MySQL และ PostgreSQL ส่งต่อทีละแถวตามที่อ่านจากสาย, ไฟล์ phai-sql ผ่าน `query_each`;
  ใช้ `db` ซ้ำใน `each` เป็นข้อผิดพลาด ไม่ panic
- **`Session::text`** ส่งคำสั่งตามที่เขียน (คำสั่งที่ prepare ไม่ได้ เช่น `START TRANSACTION WITH CONSISTENT SNAPSHOT`)
- **SQL Server** ใช้ `@P1` แทน `?` ตาม `Connection::mark`; `last_insert_id` ใช้ `@@IDENTITY`
- **ถ้า...** ไฟล์ฐานข้อมูลถูกล็อกโดยอีก process (phs dev สองตัว): ตอบ 503 พร้อมคำบอก ไม่ค้าง; เว็บหลายร้อยคนพร้อมกัน:
  การเชื่อมต่อค้างไว้ต่อ thread; ไฟล์เข้ารหัส (SQLCipher ของ phai-sql): กุญแจจากไฟล์ตั้งค่าหรือตัวแปรสภาพแวดล้อม
  ไม่อยู่ในโค้ด; ฐานข้อมูลใหญ่: อ่านทีละแถว (streaming) ไม่โหลดทั้งตารางลง RAM
- **เสร็จเมื่อ:** เทสต์ของ phai-data ผ่านกับ phai-sql, MySQL, PostgreSQL และ SQL Server จริง ทั้งตรงและผ่าน SSH

### Studio-พ3 เว็บฟอร์มไผ่: ฟอร์ม `.phf` เป็นหน้า `.phs`

ฝั่ง PHS (crate `phs-form`, post กลับแบบ 303 + session) อยู่ใน phai-phs blueprint PHS-ร2 รายละเอียดของรูปแบบอยู่ใน docs/phaiform.md "เว็บฟอร์มไผ่"

- **ไฟล์ของหนึ่งฟอร์ม** (เหมือนฟอร์ม Windows ทุกอย่าง):
  - `x.phf` ฟอร์มที่ Studio ออกแบบ (รูปแบบเดิม docs/phaiform.md, `platform = "phs"`)
  - `x.phs` หน้าที่ Studio เขียนจากฟอร์ม **ห้ามแก้ด้วยมือ** (หัวไฟล์บอกไว้ เหมือน `_ui.rs`) และ `x_ui.rs` ส่วนที่ผูกช่องกับค่า
  - `x.rs` โค้ดของคนเขียน: `fn save_click(&mut self, ui: &XUi, db: &Db)` ชื่อ event และ property เดียวกับฟอร์ม Windows
    (กฎข้อ 6: properties และ method เหมือนกันทุกที่ หน้าตาเป็นของ CSS)
- **ตัวเขียน:** phai-form `crates/phai-form/src/phs.rs` เขียน `x_ui.rs`, `x.phs`, `x.rs` ยกตัวเขียน `FORM` ของฟอร์ม Phai OS มาใช้ร่วม
  (`surface::write_form`) และ `phai_surface::html` (page/post/fields/escape) ไม่เขียนชุดที่สอง; designer เห็นเป็นฟอร์มของไผ่ (`is_phai`)
- **ปุ่มกด = post กลับเซิร์ฟเวอร์** พร้อม CSRF token ที่ phs ใส่ให้เอง ค่าในช่องกลับมาใน `ui` ก่อนเรียก
  method; ไม่มีสคริปต์ก็ใช้ได้ (ฟอร์ม HTML ล้วน) มีสคริปต์เล็กของ phs ช่วยให้ไม่กระพริบทั้งหน้า
- **กดครั้งเดียวได้ผลครั้งเดียว:** ทุกหน้าที่แสดงมี `_press` ที่ session รับได้ครั้งเดียว (เปิดค้างได้ 16 หน้า) ส่งหน้าเดิมซ้ำ (กดรัว,
  Back แล้วส่ง) ได้แค่หน้าเดิม ไม่ทำซ้ำ
- **ตารางผูก phai-sql:** DataGrid ที่ผูกตาราง (Properties > DataSource เดิมของ Studio) แสดง แบ่งหน้าที่เซิร์ฟเวอร์ เรียง แก้ แล้วบันทึกผ่าน `phs::db`;
  grid ที่มี `keys` แก้ เพิ่ม ลบแถวบนหน้าได้ตาม ReadOnly, AllowAddRows, AllowDeleteRows (Studio เขียน `ui.allow` ก่อน `load`, `load` ลดได้)
  ลบถามก่อน; รุ่นของแถว: บันทึกหรือลบเฉพาะเมื่อแถวยังเป็นอย่างที่เปิด ถ้ามีคนแก้ก่อนบอก "มีคนแก้แถวนี้ก่อน" และเปิดค่าใหม่ให้ ไม่เขียนทับ;
  Enter ในแถวที่แก้บันทึกแถวนั้น; ตารางที่ยังไม่มีแถวยังมีหัวตาราง
- **ธีม:** CSS ชุดเดียวกับฟอร์ม Windows (`theme.css` ของโปรเจกต์, ชื่อมาตรฐาน `button` `primary` `--accent`); Studio เขียน `public/phai-form.css`
  ทุกครั้งที่บันทึกฟอร์ม (`phai_form::phs::stylesheet`: วางที่ของ control ด้วยตัวแปรมาตรฐานเท่านั้น แล้ว theme.css ของเว็บทับ ตามด้วย web.css)
  ไม่มี theme.css ก็ใช้ phai:light; เปลี่ยนธีมแล้วทุกหน้าเปลี่ยน; designer ของ Studio วาดฟอร์มเว็บด้วยธีมของเว็บ
- **ภาษา:** ไทยก่อน คำแปลในไฟล์ `.pht`
- **ถ้า...** control ที่บนเซิร์ฟเวอร์ทำไม่ได้ (เช่น วาดเองด้วย Paint ทุกเฟรม, Timer ถี่): Studio บอกตอนออกแบบว่าตัวไหนไม่ไปเว็บ
  (เหมือน `left_out` ของ build for web) ไม่หายเงียบ; ฟอร์มยาวหลายพันแถว: แบ่งหน้าที่เซิร์ฟเวอร์; สองคนแก้แถวเดียวกัน:
  รุ่นของแถว; กดปุ่มรัว: `_press` ใช้ได้ครั้งเดียว; grid ที่ไม่ผูกแก้บนหน้าได้เหมือนบน Windows
- **New Project > Web > เว็บฟอร์มไผ่** = เว็บไซต์ไผ่ + ฟอร์มแรกหนึ่งตัว + `data/site.phdb` + F5 แล้วรันได้ทันที (`phs new --form`)
- **เสร็จเมื่อ:** ฟอร์มที่มีปุ่ม ช่อง และ grid ที่ผูก รันบน `phs dev` ทั้งจอใหญ่และ 375 px, สองคนแก้แถวเดียวกันได้คำบอก, ไทยครบ

### Studio-พ4 แปลงเว็บ PHP จากเมนูของ Studio

การแปลงทั้งหมด (ตัวอ่าน, ตัวเขียน, ฐานข้อมูล, แพลตฟอร์ม, ขั้น PHS-ก1 ถึง PHS-ก5) อยู่ใน `phai-phs/docs/convert-blueprint.md` ส่วนของ Studio คือทางเข้า:

- **File > Import > เว็บ PHP...** และ **Tools > PHS Converter...** เปิดหน้าต่างของตัวแปลง: ฟอร์มเดียวของตระกูล `apps/studio/src/php_convert.phf` (`_ui.rs` Studio เขียน)
  ซึ่ง `phai-converter` ของ phai-phs เปิดเดี่ยว ๆ ด้วยฟอร์มเดียวกัน ไม่มีหน้าต่างที่สอง; `phai-studio --php-convert FOLDER` เปิดตรงนั้นเลย
- หน้าต่างรัน `phs convert` / `phs convert-db` เบื้องหลัง แสดงทีละบรรทัด หยุดได้ ปิดหน้าต่างแล้วไม่ทิ้งงานค้าง; รหัสผ่านของฐานข้อมูลส่งทาง environment เท่านั้น
- แปลงเสร็จ Studio เปิดโปรเจกต์ที่ได้ (`.phj`) และ "เปิดรายงาน" เปิด `CONVERT.md` ใน Studio

### Studio-พ5 คู่มือ

- docs/web.md ของ Studio มีส่วน F5, เว็บไซต์ไผ่ และเว็บฟอร์มไผ่
- คู่มือของภาษาไผ่ (phai-phs `manual/`) มีบท "เว็บฟอร์มไผ่" และ "ย้ายจาก PHP" ที่เล่าจากการย้ายบัญชีไผ่จริง
- การขึ้นใช้จริงของบัญชีไผ่บน PHS + phai-sql เป็นงานของบัญชีไผ่ (repository `phai-erp`) และ phai-phs (convert-blueprint PHS-ก5): ย้ายข้อมูลทุกแถว นับก่อนนับหลัง
  ตรวจยอดบัญชี เก็บของเดิมไว้ ย้อนกลับได้; หน้าจอของ ERP ที่ทำใหม่เป็นเว็บฟอร์มไผ่ (Studio-พ3) ทีละหน้า

## 3. ลำดับ

| ระยะ | ขึ้นกับ |
|---|---|
| Studio-พ1 F5 ใน Phai Web Runtime | - |
| Studio-พ2 phai-data `Session` | - |
| Studio-พ3 เว็บฟอร์มไผ่ | Studio-พ1, Studio-พ2; phai-phs PHS-ร2 |
| Studio-พ4 แปลงจากเมนู | phai-phs convert-blueprint |
| Studio-พ5 คู่มือ | Studio-พ3, Studio-พ4 |
