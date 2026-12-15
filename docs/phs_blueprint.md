# phs_blueprint: เว็บฟอร์มของ Studio เป็นภาษาไผ่ (PHS)

> เล่มนี้คือแบบของส่วนที่เป็นของ Studio: เว็บฟอร์มของ Studio เขียนเป็นหน้า `.phs` กด F5 แล้วรัน ด้วยตัวควบคุมเบราว์เซอร์ของ Studio
> ตัวภาษา ตัวรัน และการแปลง PHP เป็นของ phai-phs (`phai-phs/docs/blueprint.md`) ถ้าข้อความข้างล่างพูดเรื่องเหล่านั้นต่างจากที่นั่น ให้ถือที่นั่น
> แบบของทั้งตระกูล: [blueprints.md](blueprints.md)
>
> **แบบที่ตัดสินแล้ว:** `.phs` ที่ Studio เขียนจากฟอร์มมีหัวไฟล์บอกไว้ ห้ามแก้เอง (เหมือน `_ui.rs`) ส่วนหน้า `.phs` ที่คนเขียนเองก็มีได้
> ของแบบ PHP ที่ข้อความข้างล่างใส่ไว้ในตัวรัน (include ที่คำนวณ, serialize, Reflection, regex ที่ backtrack, proc_open, PDF ผ่านเบราว์เซอร์ของคนอื่น)
> อยู่ในชั้นเข้ากันได้ (compat) ของ phai-phs ที่เปิดเองรายเว็บเท่านั้น ไม่มี AI ใน PHS

## 1. ตอนนี้มีอะไรแล้ว (ตรวจในโค้ด 2026-12-13)

| เรื่อง | มีแล้ว | ยังไม่มี |
|---|---|---|
| เว็บไซต์ภาษาไผ่ใน Studio | File > New Project > เว็บไซต์ไผ่ (`phs new`), F5/Ctrl+F5 รัน `phs dev`, หยุดได้ (`apps/studio/src/phs.rs`, docs/web.md) | ออกแบบหน้าด้วยการลากวาง: ได้แค่ `index.phs` เปล่า ๆ ที่เขียนเอง |
| เว็บฟอร์มของ Studio | ฟอร์ม `.phf` เป็น WebAssembly รันในเบราว์เซอร์ (phai-web, PWA) ตาราง data ผ่าน data server (`phai_form::web::data_server_main`) | ฟอร์ม `.phf` เป็นหน้า `.phs` ที่รันบนเซิร์ฟเวอร์ |
| เปิดด้วยเครื่องยนต์ของ Phai Browser | Build > Run as App: `phai-webapp.exe` (ข้าง Studio) เปิดเว็บในหน้าต่างของมัน วาดด้วย Phai Web Runtime (`crates/phai-webview`, docs/webview.md); Runtime ติดตั้งในเครื่องนี้แล้วที่ `%LOCALAPPDATA%\Phai\WebRuntime` | F5 ยังไม่ใช้: เว็บไซต์ไผ่เปิดเบราว์เซอร์ของเครื่อง (`run_site` เรียก `open_with_windows`), เว็บฟอร์มต้องเลือก Run as App จากเมนูเอง |
| phai-sql ในเว็บภาษาไผ่ | ร้านไผ่ (`phai-phs/examples/raan-phai`) ใช้ `phai_sql::Database` ตรง ๆ จากโค้ดของเว็บ | `phs::db` ทางมาตรฐานของทุกเว็บ (phai-phs blueprint ล1, บน phai-data) |
| แปลง PHP เป็นภาษาไผ่ | - | ทั้งหมด (phai-phs blueprint บอกแค่ว่าจะย้ายเว็บ PHP ของครอบครัวมา) |
| ชิ้นที่ยกมาใช้ได้ | `phai_surface::html` (`page`, `post`, `fields`, `escape`: ทำให้หน้า power ของ phai-os 2026-12-13), ธีม CSS ชุดเดียวกับฟอร์ม, CSRF/`__Host-` cookie/CSP ของ phs | |

## 2. ภาพที่ได้เมื่อเสร็จ

คนเปิด Studio, File > New Project > **เว็บฟอร์มไผ่** ลากปุ่ม ช่อง ตาราง ลงฟอร์มเหมือนทำโปรแกรม Windows ผูกตารางกับ
phai-sql ในหน้าต่าง Properties เขียนโค้ดตอบปุ่มใน `x.rs` เป็น Rust แล้ว **กด F5**: Studio รัน `phs dev` และเปิดเว็บใน
หน้าต่างของ Studio เอง วาดด้วย Phai Web Runtime ไม่ต้องมีเบราว์เซอร์ของใคร แก้แล้วบันทึก หน้านั้นโหลดใหม่เอง
เว็บ PHP เดิมของคน: **File > Import > เว็บ PHP...** Studio แปลงเป็นโปรเจกต์ภาษาไผ่ บอกบรรทัดที่แปลงเองไม่ได้

## 3. ระยะ (เรียงตามที่ระยะถัดไปต้องใช้)

### พ1 F5 เปิดเว็บในหน้าต่างของ Phai Web Runtime

> **ทำแล้ว 2026-12-13** โดยเปลี่ยนตามเจ้านาย: ภาษาอยู่บนหัว `.phj` (`language`) New Project ให้เลือกภาษาก่อน แทนตัวเลือก
> "เว็บ (PWA)" ใน Build > Platform; reload ไม่ต้องแก้ phai-browser (หน้าของ phs dev โหลดตัวเองอยู่แล้ว ข้อ 4 ในส่วน 5 จึงตกไป);
> ความผิดของ `.phs` ขึ้นใน Error List เพิ่มจากที่เขียนไว้ เทสต์จริง `a_site_opens_in_phai_web_runtime_and_reloads_itself`

- **เว็บไซต์ไผ่ (`[package.metadata.phs]`):** `run_site` เปิด `phai-webapp.exe URL --title ชื่อเว็บ --icon` แทน
  `open_with_windows` เมื่อ `phai-webapp.exe` อยู่ข้าง Studio และ Runtime อยู่ในเครื่อง (`phai_webview_runtime()`)
- **เว็บฟอร์ม (WebAssembly):** Build > Platform มีตัวเลือกที่สี่ **เว็บ (PWA)** ข้าง Windows, Linux, Linux ARM64
  (`ID_PLATFORM` เดิม, จำใน setting `platform = web`, แถบสถานะ `Debug · เว็บ`) เลือกแล้ว F5 และ Ctrl+F5 = `build_web(WebRun::App)`
  ที่มีอยู่, Build = `build_web(WebRun::No)`; Publish ไปที่ Publish Web App
- **หยุด (Shift+F5) ปิดหน้าต่างนั้นด้วย:** เก็บ `Child` ของ phai-webapp ไว้ (ตอนนี้ Run as App ปล่อยทิ้ง) หยุดแล้ว kill,
  Restart (Ctrl+Shift+F5) ปิดตัวเก่าก่อนเปิดตัวใหม่ ไม่ให้หน้าต่างซ้อนกันทุกครั้งที่กด F5
- **บันทึกแล้วหน้าโหลดใหม่:** phs dev build ใหม่เองอยู่แล้ว เพิ่มคำสั่ง reload ให้หน้าต่าง (phai-webview `Command::Reload`
  ถ้ายังไม่มีก็เพิ่มที่ wire ของ phai-webview และ Runtime ใน phai-browser: งานข้ามไป phai-browser ต้องบอกเจ้านายก่อน)
- **ถ้า...**
  - ไม่มี Runtime ในเครื่อง: บอกครั้งเดียวว่าติดตั้งจาก `PhaiWebRuntime-<รุ่น>-setup.exe` แล้วเปิดเบราว์เซอร์ของเครื่องแทน
    (ไม่ทิ้งคนไว้กับหน้าจอว่าง) และมีตัวเลือก Options > "เปิดเว็บด้วยเบราว์เซอร์ของเครื่อง" สำหรับคนที่อยากลองกับเบราว์เซอร์อื่น
  - ไม่มี `phai-webapp.exe` (Studio รุ่นพกพา): เหมือนข้างบน
  - Runtime ล่ม หรือคนปิดหน้าต่างเอง: phs dev ยังรันอยู่ F5 อีกครั้งเปิดหน้าต่างใหม่ ไม่ start phs ซ้ำ
  - พอร์ตชน: `phs::free_address()` อยู่แล้ว
  - Studio ปิดก่อน: ปิด phs และหน้าต่างด้วย (ไม่เหลือ process ค้าง)
  - Platform เป็นเว็บแต่โปรเจกต์ไม่มีฟอร์ม: บอกว่าไม่มีอะไรให้รันบนเว็บ ไม่ build เปล่า
- **ทดสอบ:** เทสต์จริงแบบ `a_new_site_runs_and_stops`: สร้างเว็บ, F5, รอจนหน้าต่าง phai-webapp ขึ้นและ Runtime ส่งภาพแรก,
  Shift+F5 แล้วไม่มี process เหลือ (ignored: ต้องมี Runtime)

### พ2 `phs::db`: phai-sql เป็นฐานข้อมูลเริ่มต้น

> **ทำแล้วส่วนใหญ่ 2026-12-13:** phai-data มี `Session` (การเชื่อมต่อที่ค้างไว้ ลองก่อนใช้เมื่อว่างเกิน 30 วินาที เปิดใหม่เองเมื่อหลุด
> ไม่ส่งคำสั่งซ้ำ ทิ้งธุรกรรมที่ค้างเมื่อปิด) และ `Connection::from_url`; SSH เป็น feature `ssh` (เปิดไว้) เพราะ phai-ssh
> พา phai-crypto ของ phai-os มาชนกับของ phs; ใน phai-phs ได้ crate `phs-db` (workspace ของตัวเอง ไม่ใช่ `phs::db`
> เพื่อให้ phai-phs build ได้โดยไม่มี Studio) ค่าเริ่มต้น `site.phdb` ใต้ `$PHS_DATA` หรือ `PHS_DB=mysql://...`
> ร้านไผ่ย้ายมาแล้ว รันจริงด้วย `phs dev`: หน้าแรก, API, 404, สั่งซื้อ (สต็อก 7 เป็น 5, สั่ง 999 ถูกปฏิเสธ)
> **SSH (เจ้านาย: "Copy phai-ssh into phai-phs"):** phai-ssh คัดลอกเข้า phai-phs แบบเดียวกับ phai-crypto, phai-data มี
> `net::set_ssh` ให้โปรแกรมให้ SSH ของตัวเอง phs-db ให้ phai-ssh ฉบับของ phai-phs; ที่อยู่รับ `?ssh=user@host&ssh_key_file=...`
> **ลองจริงแล้ว 2026-12-13** (เทสต์ `through_a_real_ssh_server` ของ phs-db): OpenSSH ใน Alpine-Phai (sshd ตัวชั่วคราวที่พอร์ต 2299
> `-o AllowTcpForwarding=yes`, กฎ NAT 2298 ชั่วคราว, ลบหมดแล้ว) ไป MariaDB 11.8.9 ใน VM: เปิดใน 0.28-0.43 วินาที, ไทยและ 300 KB
> ไปกลับตรง, ธุรกรรมยกเลิกได้, กุญแจเซิร์ฟเวอร์ที่ต่างถูกปฏิเสธ **แต่ช้า:** คำสั่งละ 32 ms (SELECT 1) และ 43 ms (มีค่า) ขณะที่
> client ของ MariaDB ใน VM เอง 100 คำสั่งใน 0.9 วินาที
> **หาสาเหตุแล้ว (เจ้านาย: "Find the cause"):** phai-data ส่งคำขอเป็นหลายท่อน: MySQL เขียนหัว 4 ไบต์แล้วค่อยเนื้อ และปิด statement
> แยกอีกครั้ง, PostgreSQL ส่ง Parse/Bind/Describe/Execute/Sync ห้าครั้ง ผ่าน SSH แต่ละครั้งเป็น packet ของตัวเอง sshd เขียนต่อให้ฐานข้อมูล
> ทีละท่อนโดยเปิด Nagle ท่อนหลังรอ ACK ที่ Linux หน่วงได้ถึง 40 ms แก้ใน phai-data: หนึ่งคำขอเขียนครั้งเดียว, COM_STMT_CLOSE (ไม่มีคำตอบ)
> ไปพร้อมคำสั่งถัดไป เทียบในเส้นทางเดียวกัน (VM เดียวกัน, สลับรันกัน 4 รอบ): `ssh -L` ของ OpenSSH 12-15 ms ต่อคำสั่ง, phai-ssh ก่อนแก้
> 13-19 ms, หลังแก้ 9-11 ms ที่เหลือคือเส้นทาง NAT ของ VirtualBox และตัว VM เอง (client ของ MariaDB ใน VM 0.6-1.7 ms) ไม่ใช่ phs-db
> ตัวเลข 32-43 ms ครั้งแรกเป็นช่วงที่ VM เพิ่งเปิด บน Windows ทำซ้ำไม่ได้ (delayed ACK เป็นของ Linux ฝั่งเซิร์ฟเวอร์)
> **จาก session คู่มือของ phai-phs (ลองกับฐานจริง):** SQL Server ใช้ `@P1` แทน `?` (แก้แล้ว: phs-db แปลงตาม `Connection::mark`),
> `last_insert_id` ของ SQL Server ใช้ `@@IDENTITY` (SCOPE_IDENTITY ว่างหลัง sp_executesql); MySQL ใช้ได้ทั้งหมดรวมถึงต่อใหม่หลัง KILL
> **ที่เหลือทำแล้ว 2026-12-13 (เจ้านาย: "ทำ พ2 ที่เหลือต่อเลย"):**
> - `phs serve`: `db` และ `db_key` ใน `/etc/phs/sites/*.toml` ส่งเป็น `PHS_DB` / `PHS_DB_KEY` ให้เว็บ; ไฟล์ตั้งค่าที่มีรหัสผ่าน
>   แต่คนอื่นอ่านได้ ไม่เริ่มเว็บ (บอก `chmod 600`); ไฟล์ `.phdb` หรือกุญแจ SSH ที่อยู่นอกโฟลเดอร์ข้อมูลของเว็บ ไม่เริ่มเว็บ (กำแพง
>   Landlock ไม่ให้เปิด) เว้นแต่ `wall = "0"`; เทสต์ `a_site_s_database_settings`, `what_a_database_address_holds`
> - `phs new`: เว็บใหม่มี phs-db (`data/site.phdb` ไม่ต้องตั้งอะไร) และ `.phj` บอก `language = "phs"`; `--no-db` ไม่เอา; ไม่มี
>   phai-studio ข้าง phai-phs: สร้างแบบไม่มีฐานข้อมูลและบอก ลองจริง: `phs new` แล้ว `phs dev` หน้าแรกตอบ และ `data/site.phdb`
>   เกิดเอง (build ครั้งแรก 128 วินาที เพราะ phai-data); เทสต์ `a_new_site_with_its_database_and_without`
> - อ่านทีละแถว: `Session::each` ใน phai-data, `Db::each` ใน phs-db: MySQL และ PostgreSQL ส่งต่อทีละแถวตามที่อ่านจากสาย
>   ไฟล์ phai-sql ผ่าน `query_each`; SQL Server และ Firebird ยังได้ทั้งผลก่อน ใช้ `db` ซ้ำใน `each` เป็นข้อผิดพลาด ไม่ panic
>   เทสต์: ไฟล์ 20,000 แถว, MySQL 8 จริง 5,000 แถว
> - **ยังไม่ได้:** PostgreSQL จริง (ต้องให้เจ้านายสร้างผู้ใช้ทดสอบ: รหัสผ่าน postgres เป็นของเจ้านาย); phai-sql บอกชื่อคอลัมน์ตอนจบ query
>   ไฟล์จึงดูแถวแรกก่อนหนึ่งรอบเพื่อเอาชื่อ (query ที่ต้องเรียงทั้งตารางก่อนแถวแรกทำสองรอบ) ขอ phai-sql: `query_each` ที่บอกชื่อก่อนแถวแรก

- ทำตาม phai-phs blueprint ล1: `phs::db` บน phai-data (ตัวเดียวกับ Phai Database Studio) ไม่เขียนตัวต่อที่สอง
- เว็บใหม่: `data/site.phdb` ใต้ `$PHS_DATA` เป็นค่าเริ่มต้น ไม่ต้องตั้งเซิร์ฟเวอร์ฐานข้อมูล เปลี่ยนเป็น MySQL หรือ
  PostgreSQL ได้ด้วยบรรทัดเดียวใน `phs.toml` (`db = "mysql://..."`) โค้ดของเว็บไม่เปลี่ยน
- คำสั่ง SQL มีแต่แบบผูกค่า (`?`) `phs audit` เตือน SQL ที่ต่อสตริงอยู่แล้ว
- ร้านไผ่ย้ายมาใช้ `phs::db` เป็นตัวพิสูจน์
- **ถ้า...** ไฟล์ฐานข้อมูลถูกล็อกโดยอีก process (phs dev สองตัว): ตอบ 503 พร้อมคำบอก ไม่ค้าง; เว็บหลายร้อยคนพร้อมกัน:
  การเชื่อมต่อค้างไว้ต่อ thread (ล1ข); ไฟล์เข้ารหัส (SQLCipher ของ phai-sql): กุญแจจาก `phs.toml` หรือตัวแปรสภาพแวดล้อม
  ไม่อยู่ในโค้ด; ฐานข้อมูลใหญ่: อ่านทีละแถว (streaming) ไม่โหลดทั้งตารางลง RAM

### พ3 เว็บฟอร์มไผ่: ฟอร์ม `.phf` เป็นหน้า `.phs`

> **ทำแล้ว 2026-12-13 (เจ้านาย: "ทำ พ3 ต่อเลย")** ใช้ข้อเสนอในข้อ 5 ข้อ 1 และ 2: ชื่อ "เว็บฟอร์มไผ่" และกดปุ่มแล้วส่งกลับเซิร์ฟเวอร์
> (เจ้านายแก้ได้) รายละเอียดใน docs/phaiform.md "เว็บฟอร์มไผ่"
> - phai-form: `platform = "phs"` (`crates/phai-form/src/phs.rs`) เขียน `x_ui.rs`, `x.phs`, `x.rs` ยกตัวเขียน `FORM` ของฟอร์ม
>   Phai OS มาใช้ร่วม (`surface::write_form`); designer เห็นเป็นฟอร์มของไผ่ (`is_phai`), grid เป็นตาราง
> - phai-phs `crates/phs-form` (ใหม่): ยก `phai_surface::html` (หน้าแอดมินของ phai-os) มาใช้ ไม่เขียนชุดที่สอง; post กลับ
>   แบบ 303 + session (รีเฟรชไม่ส่งซ้ำ); grid ที่ผูกอ่านทีละหน้า; phs-compile ตาม `include!("x_ui.rs")`; `phs new --form`
> - phai-surface: ตารางที่ยังไม่มีแถวยังมีหัวตาราง
> - Studio: New Project > Web > เว็บฟอร์มไผ่; บันทึกฟอร์มแล้วเขียน `x.phs` ด้วย; F5 เดิม (phs dev)
> - ลองจริง: `phs new --form` → `phai-studio --gen` → `phs dev` (build แรก 84 วินาที): GET ได้ฟอร์ม, กดทักทาย 303 กลับมาเห็นคำ
>   และแถวใหม่ในตาราง ไทยครบ, ไม่มี token 403
> - **ส่วนที่เหลือ ทำแล้ว 2026-12-13 (เจ้านาย: "ทำต่อ"):**
>   - หน้าตาจาก theme.css ของเว็บ: Studio เขียน `public/phai-form.css` ทุกครั้งที่บันทึกฟอร์ม (`phai_form::phs::stylesheet`:
>     วางที่ของ control ด้วยตัวแปรมาตรฐานเท่านั้น แล้ว theme.css ของเว็บที่ทำเป็น CSS ของเว็บแบบเดียวกับ Web App ทับ ตามด้วย web.css)
>     หน้าของฟอร์มลิงก์ไฟล์นี้; ไม่มี theme.css ก็ใช้ phai:light
>   - กดครั้งเดียวได้ผลครั้งเดียว: ทุกหน้าที่แสดงมี `_press` ที่ session รับได้ครั้งเดียว (เปิดค้างได้ 16 หน้า) ส่งหน้าเดิมซ้ำ (กดรัว
>     Back แล้วส่ง) ได้แค่หน้าเดิม ไม่ทำซ้ำ; ลองจริง: ส่งหน้าเดียวกัน 3 ครั้ง ได้แถวเดียว
>   - grid ที่ผูกและมี `keys` แก้ เพิ่ม ลบแถวบนหน้าได้ตาม ReadOnly, AllowAddRows, AllowDeleteRows (Studio เขียน `ui.allow` ก่อน
>     `load`, `load` ลดได้) ลบถามก่อน; รุ่นของแถว: บันทึกหรือลบเฉพาะเมื่อแถวยังเป็นอย่างที่เปิด ถ้ามีคนแก้ก่อนบอก "มีคนแก้แถวนี้ก่อน"
>     และเปิดค่าใหม่ให้ ไม่เขียนทับ; Enter ในแถวที่แก้บันทึกแถวนั้น; ลองจริงด้วยสองคน (curl สอง session) และในเบราว์เซอร์ทั้งจอใหญ่และ 375 px
> - **ยังไม่ได้:** ไม่มีสคริปต์ช่วยไม่ให้กระพริบ; คำแปล `.pht`; หน้าตาใน designer ของ Studio ยังวาดแบบ Phai OS; PostgreSQL
>   ยังไม่ได้ลองจริง (รอผู้ใช้ทดสอบจากเจ้านาย); grid ที่ไม่ผูกยังแก้บนหน้าไม่ได้

- **ไฟล์ของหนึ่งฟอร์ม** (เหมือนฟอร์ม Windows ทุกอย่าง):
  - `x.phf` ฟอร์มที่ Studio ออกแบบ (รูปแบบเดิม docs/phaiform.md มีเป้าหมาย `web-server` เพิ่ม)
  - `x.phs` หน้าที่ Studio เขียนจากฟอร์ม **ห้ามแก้ด้วยมือ** (เหมือน `_ui.rs`) และ `x_ui.rs` ส่วนที่ผูกช่องกับค่า
  - `x.rs` โค้ดของคนเขียน: `fn save_click(&mut self, ui: &XUi, db: &Db)` ชื่อ event และ property เดียวกับฟอร์ม Windows
    (กฎข้อ 6: properties และ method เหมือนกันทุกที่ หน้าตาเป็นของ CSS)
- **ปุ่มกด = post กลับเซิร์ฟเวอร์** (แบบ WebForms) พร้อม CSRF token ที่ phs ใส่ให้เอง ค่าในช่องกลับมาใน `ui` ก่อนเรียก
  method; ไม่มีสคริปต์ก็ใช้ได้ (ฟอร์ม HTML ล้วน) มีสคริปต์เล็กของ phs ช่วยให้ไม่กระพริบทั้งหน้า
- **ตารางผูก phai-sql:** DataGrid ที่ผูกตาราง (Properties > DataSource เดิมของ Studio) แสดง แบ่งหน้า เรียง แก้ แล้วบันทึกผ่าน `phs::db`
- **ธีม:** CSS ชุดเดียวกับฟอร์ม Windows (`theme.css` ของโปรเจกต์, ชื่อมาตรฐาน `button` `primary` `--accent`) ฟอร์มเดียว
  เปลี่ยนธีมแล้วทุกหน้าเปลี่ยน
- **ยกจากของที่มี:** `phai_surface::html` (page/post/fields/escape) ขยายเป็นตัวเขียน `.phs` ใน phai-form (คู่กับ
  `phai_form::web` ที่เขียน WebAssembly) ไม่เขียนชุดที่สอง; Studio's designer เดิมไม่ต้องรู้ว่าปลายทางเป็นอะไร
- **ถ้า...** control ที่บนเซิร์ฟเวอร์ทำไม่ได้ (เช่น วาดเองด้วย Paint ทุกเฟรม, Timer ถี่): Studio บอกตอนออกแบบว่าตัวไหนไม่ไปเว็บ
  (เหมือน `left_out` ของ build for web วันนี้) ไม่หายเงียบ; ฟอร์มยาวหลายพันแถว: แบ่งหน้าที่เซิร์ฟเวอร์; สองคนแก้แถวเดียวกัน:
  เก็บรุ่นของแถว บอกคนที่สองว่ามีคนแก้ก่อน; กดปุ่มรัว: token ใช้ได้ครั้งเดียว; ภาษา: ไทยก่อน คำแปลในไฟล์ `.pht` (phai-phs ร-ข)
- **New Project > เว็บฟอร์มไผ่** = เว็บไซต์ไผ่ + ฟอร์มแรกหนึ่งตัว + `data/site.phdb` + F5 แล้วรันได้ทันที

### พ4 `phs convert`: แปลงเว็บ PHP เป็นภาษาไผ่

> **เริ่ม 2026-12-13 (เจ้านาย: "ทำ พ4 ต่อเลย", "ฉันอยากทำ tools สำหรับ convert php เป็น phs และ database เป็น phai sql ด้วย",
> "php มันมีหลาย platform มาก ต้องมีให้เลือก platform ด้วยนะ ซึ่ง phai erp ไม่มี platform เป็น pure php")**
> - **เลือกแพลตฟอร์มได้:** `phs convert SRC DEST --platform NAME`; ไม่บอกก็ดูเอง (composer.json/composer.lock: `laravel/framework`,
>   `codeigniter4/framework`, `symfony/framework-bundle`, `yiisoft/yii2`, `cakephp/cakephp`, `slim/slim`, `laminas/*`;
>   ไฟล์ที่บอกตัว: `wp-config.php` + `wp-includes/` = WordPress, `system/core/CodeIgniter.php` = CodeIgniter 3, `artisan` =
>   Laravel) แล้วบอกว่าเห็นเป็นอะไร ไม่แน่ใจก็ใช้ `pure` และบอก; Studio: File > Import > เว็บ PHP มีช่องเลือกแพลตฟอร์ม
> - ส่วนที่ใช้ร่วม: ตัวอ่าน PHP 8 (ก1), ตัวแปลงภาษา PHP เป็น Rust และฐานข้อมูล MySQL เป็น phai-sql เหมือนกันทุกแพลตฟอร์ม;
>   **แต่ละแพลตฟอร์มเป็นชั้นของตัวเอง** (`platform/pure.rs`, `platform/laravel.rs`...): ทางเข้าเว็บ (router, `.htaccess`),
>   แม่แบบ (PHP ล้วน, Blade, Twig), การคุยกับฐานข้อมูล (PDO/mysqli, Eloquent, Query Builder, `$wpdb`), request/session ของมัน
>   เป็นของ phs; แพลตฟอร์มที่ยังไม่มีชั้นของมัน แปลงแบบ `pure` แล้วรายงานส่วนของ framework เป็น `todo!` ไม่เงียบ
> - **ลำดับ (เจ้านาย 2026-12-13: "ลองเอา pure php และ yii ก่อน ส่วนตัวอื่น ค่อยเพิ่มเติมทีหลัง ถ้ามีเสียงเรียกร้อง"):**
>   `pure` (บัญชีไผ่ คือตัวพิสูจน์) และ `yii` (Yii 2: controller/action, view, ActiveRecord, `Yii::$app->request`) ก่อน;
>   Laravel, CodeIgniter, Symfony, WordPress และตัวอื่น ทำเมื่อมีคนขอ (ตัวดูเองยังบอกชื่อได้ทุกตัว แล้วบอกว่ายังไม่มีชั้นของมัน)
> - **ขั้นของ พ4:** ก1 ตัวอ่าน PHP (`crates/phs-convert` ใน phai-phs: อ่านไฟล์ PHP ทั้ง 599 ไฟล์ของบัญชีไผ่ผ่านหมด);
>   ก2 `phs convert-db` MySQL → phai-sql (คำของ MySQL ที่ phai-sql ยังไม่รับ ให้ phai-sql รับเอง); ก3 หน้าจอ (`views/*.php`) เป็น
>   `.phs`; ก4 class และ logic เป็น Rust บนค่าแบบ PHP (`phs::php::Value`) แล้วค่อยเป็นชนิดของ Rust ทีละส่วน, เงินเป็น
>   `phs::Decimal`; ก5 เทียบหน้าต่อหน้า ของเดิมกับของใหม่ และ tests/e2e ของ ERP
> - **ก1 ทำแล้ว 2026-12-13:** phai-phs `crates/phs-convert` (ตัวอ่าน PHP 8 ของเราเอง: `lex.rs` คำ, `parse.rs` ไวยากรณ์ตามลำดับ
>   operator ของ PHP, `ast.rs`, `platform.rs` ดูแพลตฟอร์ม) และคำสั่ง `phs convert SRC [--platform NAME] [--vendor]` (ขั้นนี้อ่าน
>   อย่างเดียว ไม่เขียนอะไร: บอกแพลตฟอร์ม, ไฟล์ที่อ่านไม่ได้พร้อมบรรทัด, จุดที่ต้องให้คนแปลงพร้อมบรรทัด). อ่าน TIS-620 ได้,
>   `$s{0}` ของ PHP 7, เพดานซ้อน 400 ชั้น (ลึกกว่านั้นบอก ไม่ล้ม) บน thread ของตัวเอง stack 64 MB. **ลองกับของจริง:**
>   บัญชีไผ่ 599 ไฟล์ 57,182 บรรทัด อ่านได้หมด (pure, ต้องให้คนดู 24 จุด: include ไฟล์จากตัวแปร 16, `new $class` 3, global 3,
>   extract 1, `->$name` 1); Yii 2 สองเว็บในเครื่อง (sangtawan 602 ไฟล์, lisg3 860 ไฟล์ 165,483 บรรทัด) อ่านได้หมด ดูออกว่าเป็น
>   Yii จาก composer; sangtawan รวม vendor (Yii ทั้ง framework) 4,230 ไฟล์ 663,752 บรรทัด อ่านได้หมด 2.84 วินาที (release)
> - **จุดที่แปลงเองไม่ได้: บอกว่า "จุดนี้ต้องดู" พร้อม code** (เจ้านาย 2026-12-13: "คนไม่ดูเลย ทำได้ไหม", แล้ว "เราก็แจ้งเขาไปว่า
>   จุดนี้ต้องดูนะ เอา code มาแสดง เท่านั้นก็พอ"): ตัวแปลงทำเองทุกที่ที่ทำได้ ที่เหลือแต่ละจุดแสดงไฟล์ บรรทัด ว่าเป็นอะไร และ code
>   PHP ของบรรทัดนั้น (`phs convert`) หรือ code ของ procedure / view ที่ phai-sql ไม่รับ (`phs convert-db`) ไม่มากกว่านั้น
> - **ก2 ทำแล้ว 2026-12-13:** phai-phs `crates/phs-convert-db` และ `phs convert-db SOURCE FILE.phdb [--time-zone +07:00] [--replace]`:
>   SOURCE เป็นเซิร์ฟเวอร์ (`mysql://user@host/db`, รหัสผ่านใน `PHS_DB_PASSWORD` เท่านั้น: ใส่ในที่อยู่ถูกปฏิเสธ) หรือ dump `.sql`
>   (mysqldump, phpMyAdmin, TIS-620 ก็ได้). ไม่แปลภาษา SQL เอง: ให้ import ของ phai-sql ทำ (`phai_sql::server::import_mysql`
>   แปลเหมือนเซิร์ฟเวอร์ MySQL ของ phai-sql) MySQL กับ phai-sql จึงตรงกันที่เดียว. จากเซิร์ฟเวอร์: อ่านใน snapshot เดียว
>   (`START TRANSACTION WITH CONSISTENT SNAPSHOT`), ทีละแถว เขียนเป็นส่วนละ 8 MB ไม่เก็บทั้งตาราง, BLOB เป็น hex, BIT เป็นตัวเลข,
>   TIMESTAMP อ่านและเขียนในเขตเวลาของไฟล์ ไม่ขยับ, คอลัมน์ generated ให้ phai-sql คำนวณเอง, view ซ้อน view ทำตามลำดับที่ได้,
>   trigger หลังแถว, procedure / function / event (phai-sql ไม่มี) แสดงพร้อม code. เขียนข้าง ๆ เป็น `.part` ตั้งชื่อเมื่อครบ: พลาดกลางทาง
>   ไม่เหลืออะไร; นับแถวทุกตารางในไฟล์เทียบที่อ่านมา ไม่ตรงจบด้วย 1. ตั้ง `PHS_DB_KEY` แล้วไฟล์เข้ารหัส (เหมือน db_key ของเว็บ).
>   **ลองกับของจริง:** schema ของบัญชีไผ่ (`database/schema`, 125 ตาราง) และ seed ทั้ง 5 ไฟล์ ลง MySQL 8.0.27 แล้วแปลง: จาก
>   เซิร์ฟเวอร์ 3.9 วินาที, จาก mysqldump ของมัน 3.6 วินาที; ทั้งสองทาง 125 ตาราง 8,957 แถว 68,840 ค่า เทียบกับ MySQL ทีละค่าด้วย
>   sqlite3 ของ Python เป็นกรรมการ: ต่างกัน 0. ที่ต้องเพิ่มระหว่างทาง: phai-data `Session::text` (ส่งคำสั่งตามที่เขียน: MySQL ไม่ยอม
>   prepare `START TRANSACTION WITH CONSISTENT SNAPSHOT`, error 1295), phai-sql รับ `b'0101'` และ `0b0101` (DEFAULT ของคอลัมน์ BIT)
> - **ก3 หน้าจอ (แผน 2026-12-13, เจ้านาย: "Go on to ก3 first"):** สำรวจ `views/` ของบัญชีไผ่ 288 ไฟล์ด้วยตัวอ่านของ ก1:
>   253 ไฟล์ (88%) มีแค่ HTML, แสดงค่า, `if`, `foreach` และตั้งค่าครั้งแรกบนสุด ตรงกับที่ `.phs` มีพอดี; 35 ไฟล์ทำงานเอง
>   (ตั้งค่าซ้ำ 10, ตั้งค่าใน block 21, `for`, `+=`) ซึ่ง `.phs` ไม่มี (หน้าไม่เปลี่ยนค่า); ฟังก์ชันของ PHP ที่ใช้มี 70 ตัว
>   (`e` 2,123 ครั้ง `t` 1,680) ส่วนที่เรียก class ของ ERP เอง (`View::partial` 83, `Auth::can` 19...) เป็นของ ก4. ทางที่ทำ:
>   1. **ค่าแบบ PHP ใน Rust: `phs::php`** (ใน crate phs, ไม่พึ่งใคร): `Value` (null, bool, int, float, string, array เรียงตามที่ใส่,
>      ฟังก์ชัน) ตามกฎของ PHP 8 (`==` กับ `===`, ค่าจริงเท็จ, ต่อข้อความ, เลขทศนิยมเป็นข้อความแบบ precision 14, `round`
>      แบบ PHP), ฟังก์ชันของ PHP ที่หน้าใช้เป็น `f::ชื่อ(&[ค่า...])`; ส่งออกในหน้าด้วย `<?= ?>` (Display) และใน `<script>` เป็น JSON (ToJson)
>   2. **ทุก view เป็น part** `parts/<โฟลเดอร์>__<ชื่อ>.phs` (`views/accounting/bank-book.php` เป็น `accounting__bank-book`)
>      รับ `$data` ทั้งก้อน (`Part = Value`) และตัวแปรที่ view อ่านเป็น `let` บนสุด (แบบ `extract`); `views/layouts/*.php` เป็น
>      `layouts/*.phs` (`$content` เป็น `<?slot ?>`); `View::partial('x', [...])` เป็น `<?part "x" ... ?>`
>   3. **escape:** `<?= e($x) ?>` เป็น `<?= x ?>` (ภาษาไผ่ escape ตามที่ค่าไปอยู่เอง); `json_encode` ใน `<script>` เป็น `<?= x ?>`
>      (JSON); ค่าที่ PHP ส่งออกโดยไม่ escape เป็น `<?raw f::raw(...) ?>` ให้ได้เหมือนเดิมทุกตัวอักษร และบอก "จุดนี้ต้องดู" พร้อม code
>      ถ้าไม่รู้ว่าค่านั้นปลอดภัย
>   4. ฟังก์ชันและ class ของ ERP เอง (`t`, `url`, `asset`, `Auth::can`...) เรียกผ่าน `app::` ของเว็บที่แปลง ซึ่ง ก4 เขียนจาก PHP
>      ของ ERP; ก่อน ก4 มีแค่ชื่อ (เรียกแล้ว panic บอกว่ารอ ก4) เพื่อให้ build ตรวจหน้าจอได้
>   5. 35 ไฟล์ที่ทำงานเอง: ส่วนที่ทำงานย้ายไปเป็นฟังก์ชันใน `.rs` ของ part (ใช้ตัวแปลงคำสั่งของ ก4) ขั้นนี้บอกเป็นรายการไว้ก่อน
>   **เสร็จเมื่อ:** `phs convert SRC --out DIR` เขียนเว็บ PHS ที่มี view ทั้ง 253 เป็น `.phs` และ `phs build` ผ่าน
>   **ก3 ทำแล้ว (2026-12-13, phai-phs `crates/phs-convert/src/view.rs`, `out.rs`, `crates/phs/src/php.rs`):**
>   `phs convert D:\DesktopServer\www\phaierp --out DIR` เขียน **243 จาก 288 view เป็น `.phs`** และ **`phs build` ผ่าน** (build ใหม่
>   หมด 11 วินาที, โปรแกรม debug 1.3 MB) อ่านและแปลง 0.6 วินาที. ต่างจากแผน (253) เพราะตอนสำรวจยังไม่รู้ว่าค่าไปอยู่ตรงไหนของ HTML:
>   ตอนนี้ตัวแปลงใช้ตัวอ่าน HTML ของ phs build เอง (`phs_compile::html::Tokenizer`) ค่าแต่ละตัวจึงเขียนตามที่ build จะรับ และที่ build
>   ไม่รับ (ค่าใน `style=` 19, `on...=` 6, ชื่อ attribute จากตัวแปรเช่น `<input <?= $attrs ?>>`, `<script src>` จากตัวแปร) view นั้นไม่เขียน
>   บอกเหตุพร้อม code. ที่เขียนได้เพิ่มจากแผน: `<?= $on ? ' selected' : '' ?>` เป็น `<?phs if ?>`, closure ที่เขียน attribute
>   (`$tip(t('x'))`) เขียนตัวมันลงตรงที่เรียก, `'<a href="' . $x . '">'` แยกทีละชิ้น, `asset('js/x.js')` ที่มีไฟล์จริงใน `public/` เป็น
>   `BUILD.asset("/js/x.js")`, ใน attribute ค่าที่ PHP escape แล้วอ่านกลับแล้ว escape ใหม่ (browser ได้ค่าเดียวกัน), `rawurlencode`
>   ในที่อยู่ทิ้ง (ภาษาไผ่เข้ารหัสแบบเดียวกัน). 45 ที่เหลือ (รวม layout ทั้งสองของ ERP ที่คำนวณเมนู) ทำงานเอง: ตั้งค่าซ้ำ, `$a['k'] =`,
>   `.=`, `for`, `break` ของ ก4. part ที่ถูกใช้แต่ยังไม่ได้เขียน มีตัวแทนที่ตอบ 500 บอกชื่อ view. จุดนี้ต้องดู 119 (ส่วนใหญ่ค่าที่ PHP
>   ส่งออกโดยไม่ escape) อยู่ใน `CONVERT.md` ของเว็บที่แปลง พร้อม code. ชื่อของ ERP ที่หน้าเรียก 45 ชื่ออยู่ใน `src/app.rs` รอ ก4.
>   เขียนซ้ำได้ (โฟลเดอร์มี `.phs-convert`): view ที่หายไปเอา part ออก, ไฟล์ที่คนเพิ่มเองอยู่ต่อ; โฟลเดอร์ของคนอื่นหรืออยู่ในเว็บ PHP ไม่เขียน.
>   **เวลา** (เจ้านาย: "น่าจะมีเวลาที่จะ convert เสร็จด้วยน่าจะดี"): จบแล้วบอกเวลาที่เสร็จและใช้ไปเท่าไร ทั้งบนจอและท้าย `CONVERT.md`;
>   `phs convert-db` จากเซิร์ฟเวอร์บอกทุก 5 วินาทีว่าไปแล้วกี่แถวจากราวเท่าไร (TABLE_ROWS ของ MySQL) อีกราวเท่าไรและเสร็จราวกี่โมง
>   (ลองตาราง 2,000,000 แถว: ที่ 5 วินาทีบอกอีกราว 68 วินาที เสร็จจริงที่ 74.8 วินาที ครบ 2,000,000 แถว); จาก dump บอกเมื่อจบเท่านั้น
>   (phai-sql นำเข้าทั้งก้อนในธุรกรรมเดียว)
> - **ก4 class และ logic (แผน 2026-12-13, เจ้านาย: "Go on to ก4"):** สำรวจ `src/` ของบัญชีไผ่ 213 ไฟล์ 30,449 บรรทัดด้วยตัวอ่านของ ก1:
>   class 210 (method แบบ static 699 แบบ object 631, interface 1, ไม่มี trait ไม่มี generator ไม่มี `global` ไม่มี `eval`), `throw` 490
>   (เกือบทั้งหมด `HttpException`) `try` 54, `new` 428, `App::db()` 596 ครั้ง, `Auth::can` 184, closure 532, พารามิเตอร์แบบ `&` 50,
>   ฟังก์ชันของ PHP 211 ชื่อ (`t` 1,739, `round` 294, `date` 266, `preg_*` 160...) ที่ `phs::php::f` ยังไม่มีราว 120 ชื่อ; Router อ่าน
>   attribute ของ method ด้วย Reflection (`#[Get('/x/{id}')]`), ฐานข้อมูลผ่าน PDO ที่เดียว (`src/Core/Db/Db.php`). ทางที่ทำ ทีละขั้น:
>   1. **ก4.1 ตัวเขียน PHP เป็น Rust** (`phs-convert` `code.rs`): ทุก function และ method เป็นฟังก์ชัน Rust บน `phs::php::Value`
>      ที่คืน `Result<Value, Throw>` (`throw` เป็น `Err`, `try/catch/finally` ตามลำดับชั้นของ class, เรียกต่อด้วย `?`); array เป็นค่า
>      แบบ PHP (คัดลอกเมื่อเขียน: `Arc::make_mut`), object เป็นตัวชี้ (`Value::Obj`), พารามิเตอร์ `&` เขียนคืนหลังเรียก, ค่า static ของ
>      class อยู่ได้หนึ่งคำขอ (เหมือน PHP เริ่มใหม่ทุกคำขอ); ตาราง class ที่ตัวแปลงเขียนเอง: แม่ ลูก ค่าคงที่ method ไหนอยู่ class ไหน
>      และ Reflection ส่วนที่ ERP ใช้ (method, attribute, ชนิดของพารามิเตอร์) รู้ได้ตั้งแต่ตอนแปลง ไม่ต้องดูตอนรัน.
>      **เสร็จเมื่อ:** `src/` ทั้ง 213 ไฟล์เป็น Rust และ `phs build` ผ่าน ที่แปลงไม่ได้เป็น `f::todo` พร้อม "จุดนี้ต้องดู"
>      **ทำแล้ว (2026-12-13):** `phs::php::rt` (phai-phs f63fc58 และต่อจากนั้น) object เป็นตัวชี้ (`Value::Obj`), ตาราง class ที่เว็บที่แปลง
>      ลงทะเบียน (แม่ interface method ชื่อไม่สนตัวพิมพ์ ค่าคงที่ ค่าเริ่มของ property), `new`/`call`/`scall` (`self::` `parent::`
>      `static::` ตามที่ PHP ผูก), exception เป็น `Err(Throw)` กับ class ของ PHP 8 เอง (`Exception` `Error` และลูก), static ของ class
>      และ `global`/`static $x` อยู่หนึ่งคำขอ, เขียนลง array แบบ PHP (`$a['x'][] = v` สร้างเมื่อเป็น null คัดลอกเมื่อใช้ร่วม), `echo` และ
>      `ob_*`, ฟังก์ชันของ PHP ที่เขียนลงอาร์กิวเมนต์ (`sort` `usort` `array_push` `array_shift`...) และที่เกี่ยวกับ object/class;
>      `unset` ของ array ไม่เป็นกำลังสองแล้ว (200,000 ตัวไม่ถึง 2 วินาที). ตัวเขียน `phs-convert/src/code.rs`: ตัวแปรทั้งหมดของฟังก์ชันเป็น
>      `let mut` ข้างบน, อ่านเป็นสำเนา (ไม่มีค่าไหนถูกยืมขณะเขียนอีกค่า), ใน `try` แทน `?` ด้วย `match` ที่เก็บ exception แล้วออกจาก
>      block ของ try (ไม่ใช้ closure: `return` `break 2` ข้าม try ได้), `switch` ตกต่อด้วยลำดับ, `for` ที่ `continue` ยังทำขั้นถัดไป,
>      `foreach (... as &$v)` เขียนคืนทุกรอบ, พารามิเตอร์ `&` เขียนคืนที่ของผู้เรียกหลังเรียก (ฟังก์ชันและ method ของเว็บ และของ PHP),
>      อาร์กิวเมนต์ที่มีชื่อเรียงตาม parameter เมื่อรู้ว่าเรียกอะไร. **บัญชีไผ่:** `src/` 211 ไฟล์ (ไม่รวม `tests/` ของมัน) เป็น Rust 36,976
>      บรรทัด (class 210, method 1,325, ฟังก์ชัน 6) รวมกับหน้าจอ 243 หน้า `phs build` ผ่าน (156 วินาทีจากศูนย์); `src/app.rs` ที่หน้าเรียก
>      ไปที่ code จริงแล้ว. จุดนี้ต้องดู 36 (`use (&$x)` ของ closure และ `=&` เขียนเป็นสำเนา 13, เขียนลงที่ที่เขียนไม่ได้ 8, `return` ใน try
>      ที่มี finally 5, `require` 5 ของ ก4.3...), ฟังก์ชันของ PHP ที่ยังไม่มี 119 ชื่อ (`preg_match` 114 ครั้ง, `addcslashes` 46,
>      `preg_replace` 38, `pack` 31...) เรียกแล้วเป็น exception บอกชื่อ: งานของ ก4.2. **ตรวจว่าทำเหมือน PHP:** test `run_php` แปลง
>      โปรแกรม PHP 3 ตัว (`tests/php`: class แม่ลูก interface `static::` clone `__toString` nullsafe, exception ผ่าน `array_map`
>      `finally` rethrow `Error` ของ PHP, static var `&` switch `break 2` `continue 2` `for` destructuring `??=` match closure `usort`...)
>      build กับ phs แล้วรัน: ผลตรงกับ php 8.2 ทุกตัวอักษร
>   2. **ก4.2 ฟังก์ชันของ PHP ที่ ERP ใช้** ทีละตัว เทียบกับ php 8.2: regex ของเราเอง (ส่วนของ PCRE ที่ `preg_*` ใช้), วันเวลาตามเขต
>      (`date`, `strtotime`, `DateTimeImmutable`), `hash`/`hash_hmac`/`random_bytes`/`password_hash` ผ่าน phai-crypto, base64, `pack`,
>      ไฟล์ในโฟลเดอร์ข้อมูลของเว็บ; ส่วนลายเซ็น PDF, XAdES, openssl, zip, DOM, curl (esign, PdfKit, AI) ทีหลัง บอกเป็นจุดนี้ต้องดู
>      **เสร็จ 2026-12-13** (เจ้านาย: "Go on to ก4.2"): phai-phs `crates/phs/src/php/` `re.rs` (regex ของเราเอง: backtracking
>      ที่มีเพดานก้าวตามความยาวข้อความ ไม่ค้าง, `\p{Thai}`, lookbehind, group ชื่อ...), `preg.rs`, `hash.rs` (bcrypt ของเรา ตาราง
>      Blowfish คำนวณจาก π), `text.rs` (`pack`/`unpack`, base64, iconv TIS-620...), `file.rs`, `datetime.rs`; `Value::Bytes` ให้ string
>      ที่ไม่ใช่ UTF-8 อยู่ครบทุก byte. เทียบกับ php 8.2: preg 123 กรณี, ฟังก์ชันอื่น 275 กรณี + bcrypt ทั้งสองทาง, และผ่านตัวแปลง
>      (`run_php`: วันเวลา, preg ที่เขียนลง `$m`, `array_walk` by-ref, bytes, ไฟล์) ตรงทุกตัวอักษร. ตัวแปลงถาม phs ว่ามีฟังก์ชันอะไร
>      อยู่ที่ไหน (`f::rust_path`) ไม่มีรายชื่อของตัวเอง. บัญชีไผ่: ฟังก์ชันที่ยังไม่มี 119 → 39 ชื่อ (session/header ของ ก4.3, curl,
>      openssl, proc, stream, gz ที่บอกเป็นจุดนี้ต้องดู), แปลง 10 วินาที `phs build` ผ่าน 127 วินาที
>      **ตัวแปลงเป็นฟอร์มใน Studio** (เจ้านาย: "เขียนเป็น form ไว้เป็น tools ด้วยนะ"): Tools > Convert a PHP Site... (แปลงเว็บ PHP...)
>      คือ `apps/studio/src/php_convert.phf` ฟอร์มของ Studio เอง (`_ui.rs` Studio เขียน) เลือกเว็บ PHP แพลตฟอร์ม ที่เขียนเว็บใหม่ และ
>      ฐานข้อมูล (MySQL หรือ dump, รหัสผ่านให้ `phs convert-db` ทาง environment เท่านั้น) แล้วรัน `phs convert`/`convert-db` เบื้องหลัง
>      แสดงทีละบรรทัด หยุดได้ ปิดหน้าต่างแล้วไม่ทิ้งงานค้าง "เปิดรายงาน" เปิด CONVERT.md ใน Studio; `phai-studio --php-convert FOLDER`
>      เปิดตรงนั้นเลย. ลองแปลงเว็บ PHP ในโฟลเดอร์ชื่อไทยผ่านฟอร์ม: เสร็จ ภาพอยู่กับ commit นี้ไม่ได้ (ภาพใน scratchpad); ส่วนฐานข้อมูล
>      ยังไม่ได้ลองผ่านฟอร์ม
>   3. **ก4.3 ชั้น pure:** ทางเข้าเว็บเป็นของ phs: route ใน attribute อ่านตอนแปลง แต่ละที่อยู่เป็นไฟล์ใน `pages/` (`/x/{id}` เป็น
>      `pages/x/[id].rs` ที่มี `get`/`post`/`put`/`delete` เรียก method ของ controller), `Request`/`Response`/`header()`/session/cookie/
>      `$_GET` `$_POST` `$_SERVER` เป็นของ phs, PDO เป็น phs-db (phai-sql จาก ก2 หรือ MySQL), CSRF เป็นของ phs
>      **แผนที่ทำจริง (2026-12-13, หลังสำรวจ; เจ้านายแก้ได้):** ไม่เขียน route ของ ERP เป็นหน้า แต่ให้ **ทางเข้าของเว็บเองทำงาน**
>      (`public/index.php` → `App::run()` → Router ของมันที่อ่าน attribute ด้วย Reflection → controller → `View::render`) แล้ว
>      **phs เป็น PHP ให้มัน** เหตุ: สิ่งที่ Router ของ ERP ทำ (ตรวจสิทธิ์จาก `#[Program]` `#[Action]` `#[Guest]`, `Validator` เติม object
>      จาก body, route ของ `Resource` แบบ CRUD, `/print` เป็น PDF, หน้า error ตามว่าเรียกจาก API หรือหน้าเว็บ, CSRF, ภาษาจาก cookie)
>      เป็น code ของเว็บที่แปลงแล้วอยู่แล้ว: เขียนเป็นหน้าคือเขียนของ ERP ใหม่ด้วยมือ (ผิดได้ ไม่ใช่ "pure"). PHP ล้วนทุกเว็บมีแบบนี้
>      สองแบบ: ทางเข้าเดียว (`.htaccess` ส่งทุกที่อยู่ไป `index.php`) หรือไฟล์ละหน้า (`/cart.php`): ทั้งสองคือ "ไฟล์ PHP ใน public
>      เป็นหน้าที่รัน code ของมัน" ต่างกันแค่ที่อยู่ที่ส่งมา. ที่ phs ต้องมี:
>      - **SAPI:** `$_SERVER` `$_GET` `$_POST` `$_COOKIE` `$_FILES` `$_REQUEST` จากคำขอของ phs ทุกครั้ง, `php://input`, `header()`
>        `http_response_code` `headers_sent` `setcookie`, output (`echo`/`ob_*`) เป็น byte ส่งเป็นคำตอบของ phs (รูป, PDF ครบทุก byte)
>      - **session:** `session_start/name/status/regenerate_id/destroy/set_cookie_params`, `$_SESSION` เก็บเป็นไฟล์ `sess_<id>` แบบที่ PHP
>        เก็บ (`serialize` ของ PHP, เขียนเอง) ในโฟลเดอร์ข้อมูลของเว็บ, หมดอายุตาม `gc_maxlifetime`; id สุ่มจาก kernel
>      - **`require`/`include` ที่ชื่อมาจากค่า:** ตัวแปลงเขียนตารางไฟล์ PHP ของเว็บ (ที่อยู่เดิม → ฟังก์ชันของมัน) ไฟล์ที่ `return [...]`
>        (ภาษา) เป็น code ด้วย; view เป็น part ของ ก3 ที่ได้ตัวแปรของที่เรียก (`extract($data)` + ตัวแปรของฟังก์ชัน) เป็นข้อมูลของมัน;
>        `config.php` ไม่แปลง (มีรหัสผ่าน): อ่านตอนรันด้วยตัวอ่านค่าของ PHP (`return` + array แบบ `var_export` ที่ `saveConfig` เขียน)
>      - **Reflection:** ตัวแปลงเขียน attribute ของ class/method และพารามิเตอร์ (ชื่อ ชนิด ค่าเริ่มต้น) ลง `ClassInfo`/`MethodInfo`;
>        `ReflectionClass` `ReflectionMethod` `ReflectionParameter` `ReflectionNamedType` `ReflectionAttribute` เท่าที่ ERP ใช้ (13 ที่);
>        `RecursiveDirectoryIterator` เห็นไฟล์ PHP ที่แปลงแล้วตามที่อยู่เดิม
>      - **PDO บน phs-db:** `PDO` `PDOStatement` `PDOException` (prepare/execute/fetch/fetchAll/fetchColumn/rowCount/lastInsertId/
>        ธุรกรรม/`getColumnMeta`) ไปที่ phai-sql จาก ก2 (หรือ MySQL ตาม dsn); SQL ของ MySQL ที่ phai-sql ยังไม่รับ เพิ่มใน phai-sql
>      - **ทางเข้า:** ตัวแปลงเขียนหน้า `pages/` ที่รับทุกที่อยู่ (phs ต้องมี route `[...rest]`) แล้วรัน `public/index.php` ที่แปลงแล้ว;
>        ไฟล์ใน `public/` ที่ไม่ใช่ PHP เป็นไฟล์ของ phs ตามเดิม
>      ก4.3 เสร็จเมื่อ: `phs dev` ของบัญชีไผ่ที่แปลงแล้วบนไฟล์ phai-sql ของ ก2: `/api/login` เข้าระบบได้ (session, CSRF, bcrypt ของ ก4.2),
>      API ที่อ่านข้อมูล (`/api/uoms` ...) ตอบ JSON เหมือน PHP, หน้าที่ใช้ layout บอกจุดนี้ต้องดู (layout เป็นของ ก4.4)
>      **เสร็จ (2026-12-14):** phai-phs 96c8d3a 107b1e6 0cc7bde bda65c3 และ commit หน้าทางเข้า; phai-data `kinds`/`tables` (3861206 5c60f13).
>      PDO ไปที่ไฟล์ Phai SQL ทาง MySQL server ของ phai-sql ในโปรแกรมเดียวกัน (DECIMAL, SHOW, ตารางของคอลัมน์ แบบ MySQL โดยไม่เขียนซ้ำ).
>      เทียบกับ PHP 8.2 ตัวจริงบนข้อมูลเดียวกัน: `/api/login` (รหัสผิด/ถูก) เหมือนทุกไบต์, API อ่านข้อมูล 108 ตัว เหมือนทุกไบต์ 107 ตัว
>      (`/api/users` ต่างแค่เวลา login). หน้าที่ใช้ view ตอบ 500 "View not found" (ก4.4). เจอบั๊กของ phai-sql: WAL + `DEFAULT
>      CURRENT_TIMESTAMP` แล้ว INSERT panic (รายละเอียดและวิธีทำซ้ำ: HANDOFF ของ phai-phs) แก้แล้วใน phai-sql 5dff03d
>   4. **ก4.4** view ที่ทำงานเอง 45 ไฟล์ (รวม layout): ส่วนที่ทำงานเป็นฟังก์ชันใน `.rs` ของ part ด้วยตัวเขียนของ ก4.1
>      **ทำแล้ว 2026-12-14** (phai-phs f285245, 21a91bb, b9b9efb): เว็บที่มี front controller (`public/index.php`) เขียน `views/` เป็นโค้ด
>      ด้วย (ส่วน `.phs` ของ ก3 ยังเขียนอยู่) ให้ `View::render` ของเว็บเอง (is_file, extract, require, ob_*) รันได้อย่าง PHP. ระหว่างทาง
>      ตัวเขียนโค้ดได้: ช่องที่ข้ามใน `[, $a] =`, `strtotime` วันในสัปดาห์ (`monday this week`...), `return` ผ่าน finally,
>      `use (&$x)` (กล่องที่ใช้ร่วมกัน), `$h = &$a[$k]`: จุดที่ CONVERT.md ของบัญชีไผ่ชี้ 23 → 0. เทียบกับ PHP 8.2 บนข้อมูลตัวอย่างของ
>      บัญชีไผ่เอง (`php bin/phai demo`) 139 หน้า: เหมือนทุกไบต์ 107 หน้า; MRP สั่งรันทั้งสองฝั่งได้แผนเดียวกัน. ที่ต่างคือ PDF/zip:
>      หน้าพิมพ์ PHP ส่ง PDF ที่ browser ทำ (`proc_open`) phs ส่ง HTML, `/etax/xml` ต้องการ `ZipArchive` (ยังไม่มีใน phs::php: ก5)
>   **ก4 เสร็จเมื่อ:** บัญชีไผ่ที่แปลงแล้ว รันด้วย `phs dev` บนไฟล์ phai-sql จาก ก2: เข้าระบบได้ เปิดหน้าในเมนูได้ (ก5 เทียบทีละหน้ากับ PHP)
>   5. **ก5 เทียบหน้าต่อหน้า: ส่วนแรกทำแล้ว 2026-12-14** (phai-phs dcf2e48): phs::php มี `proc_open` และ stream, `ZipArchive` (ตาม
>      APPNOTE, deflate ด้วย phai-gzip ของ phai-os; php82 เปิด zip ที่ phs เขียนได้ และกลับกัน), `gzcompress`/`gzinflate`/`gzencode`;
>      `(string)` เก็บ bytes, `"\xff"` เป็น byte. หน้าพิมพ์ของบัญชีไผ่ได้ PDF จาก Edge อย่าง PHP: 139 หน้า เหมือนทุกไบต์ 127 หน้า,
>      12 หน้า PDF ต่างแค่วันที่ที่ Edge ใส่และเลข node ภายในของ Edge ที่เปลี่ยนเองทุกรอบ (ขอซ้ำ 3 ครั้งต่อฝั่ง: ตรงกันทุกไบต์เมื่อไม่นับวันที่).
>      ฟังก์ชันที่ยังไม่มี 21 ชื่อ (curl_*, openssl_* ของลายเซ็น, stream_socket_*). **ที่เหลือของ ก5:** tests/e2e ของบัญชีไผ่บน phs,
>      หน้าที่เขียนข้อมูล (POST) ทีละหน้า, 9 แบบที่ข้อมูลตัวอย่างไม่มี (envelopes, files, signatures, stock-counts)
     **tests/e2e ของบัญชีไผ่บน phs (2026-12-14, phai-phs 13f3bad..b8c1a24):** install ผ่านบน phs แล้ว; master 77/78, inventory 98,
     purchase 99, sales 97, production 80 เท่า PHP. ที่แก้ใน phs ระหว่างทาง: PDO เลือกฐานจาก DSN และปิด connection เมื่อจบ request
     อย่าง PHP, `set_time_limit` จริง, `.=` ต่อในที่ (เดิมกำลังสอง: INSERT 692 KB ค้างเกิน 300 วินาที), `$s[$i]` และ preg_* เป็นไบต์,
     ไฟล์ที่ไม่ใช่ PHP ของเว็บ (SQL ของตัวติดตั้ง) ไปกับเว็บ, finfo/getimagesize, inflate_*, ขนาด body 8 MB อย่าง PHP,
     phai-crypto ลงลายมือชื่อ RSA ได้ตรงทุกไบต์กับ OpenSSL. ต่อมา (phai-phs 4e13ba7..4bf75e7): openssl_* (PKCS#12 แบบใหม่ AES
     และแบบเก่า 3DES/RC2 ของ Windows, sign/verify SHA-2, x509_parse) และ DOMDocument + DOMXPath + C14N 1.0 เท่า PHP 8.2 ทุกไบต์,
     var_dump, สคริปต์ command line ของเว็บ (`<site> cli bin/phai`), แก้ race ของ rt::register. e2e รอบใหม่: install 39, master 78,
     inventory 98, purchase 99 เท่า PHP (ที่เหลือดู HANDOFF ของ phai-phs)
> - ผลของบัญชีไผ่ที่แปลงแล้ว: ข้อเสนอ `D:\Project.Rust\phai-erp` (โปรเจกต์ Rust ใหม่; เจ้านายแก้ได้) ไม่เขียนลงที่เก็บ phai-erp เดิม

- คำสั่งของ phs (ใช้ได้โดยไม่มี Studio) และ Studio เรียกจาก File > Import > เว็บ PHP...
- **แปลงสิ่งที่ PHP ใช้มากที่สุดก่อน:** HTML ที่มี `<?php echo ?>`/`<?= ?>` เป็น `.phs` (`<?= ?>` ของภาษาไผ่ escape ให้เอง)
  if/foreach/while, ตัวแปร, `include`/`require` (เป็น layout หรือ partial), `$_GET` `$_POST` `$_SESSION` `$_COOKIE`,
  `header()`, `mysqli_*` และ PDO เป็น `phs::db` (คำสั่งที่ต่อสตริงเปลี่ยนเป็นแบบผูกค่า), `htmlspecialchars` ทิ้ง (escape เองอยู่แล้ว)
- **ที่แปลงเองไม่ได้:** `eval`, ตัวแปรของตัวแปร (`$$x`), `extract`, ฟังก์ชันเรียกด้วยชื่อในสตริง, คลาสซับซ้อน ใส่เครื่องหมาย
  `todo!("PHP บรรทัด 42 ของ cart.php: ...")` ไว้ตรงนั้น โปรเจกต์ build ไม่ผ่านจนคนแก้ (ไม่มีอะไรหลุดเงียบ) และรายงานรายการทั้งหมด
- **ไม่รัน PHP เลย:** อ่าน PHP ด้วยตัวอ่านของเราเอง (ตาม grammar ของ PHP 8) ไม่เรียก php.exe ไม่ดาวน์โหลดอะไร
- **ตัวพิสูจน์คือ Phai ERP ของจริง** (เจ้านาย 2026-12-13: "พ4 และ พ5 << ใช้ phai erp ของจริงเลย", "ฉันมีแนวทางที่จะเปลี่ยน
  เป็น phs + phai sql อยู่แล้ว") ไม่ใช่เว็บเล็กก่อน: บัญชีไผ่ย้ายเป็น **PHS + phai-sql** ทั้งระบบ **ตามแนวทางของเจ้านาย**
  (ยังไม่ได้เขียนไว้ในไฟล์ที่ผมเห็น: เมื่อเจ้านายเล่า จดลงที่นี่ก่อนเริ่ม พ4)
  - ของจริงอยู่ที่ `D:\DesktopServer\www\phaierp` (github kirati-ai/phai-erp, commit 31bca1d วันนี้): PHP 599 ไฟล์ ราว 57,000 บรรทัด
    (`src/Core`, `src/Modules`, `views/` accounting, auth, crud, doc, esign...) ฐานข้อมูล MySQL ผ่าน PDO ที่เดียว (`src/Core/Db/Db.php`)
    schema `src/phaierp_schema.sql` และ `database/schema` (ตาราง `ENGINE=` 126 ที่)
  - เป็น repository ของมันเอง: session ของ Studio อ่านได้ ไม่แก้ที่นั่น ผลของการแปลงไปอยู่ที่ใหม่ (ที่ไหน ชื่ออะไร เจ้านายบอก)
  - **SQL ของ MySQL ที่ phai-sql ต้องรับหรือตัวแปลงต้องเปลี่ยน** (นับจากของจริง): `AUTO_INCREMENT` 20, `DATE_FORMAT` 6,
    `GROUP_CONCAT` 2, `ON DUPLICATE KEY` 1, `NOW()` 1, `ENGINE=` 126; ข้อเสนอ: ให้ phai-sql รับคำของ MySQL เหล่านี้เอง (phai-sql
    มีเซิร์ฟเวอร์ MySQL อยู่แล้ว) ดีกว่าแปลงทีละคำสั่งในตัวแปลง แก้ที่ชั้นล่างครั้งเดียว ทุกเว็บ PHP+MySQL ที่ย้ายมาได้ด้วย
  - เงิน: `phs::Decimal` (phai-phs ล4) ไม่ใช่ f64; PDF ใบกำกับ: phai-pdf; e-Tax และลายเซ็น (`views/esign`): ยกตามที่ ERP ทำ
  - **ยืนยันว่าเหมือนเดิม:** ข้อมูลชุดเดียวกัน ขอหน้าเดียวกันจาก ERP เดิม (PHP+MySQL) และ ERP ใหม่ (PHS+phai-sql) เทียบผลทีละหน้า
    และตัวเลขทางบัญชีทุกรายงานต้องตรงทุกสตางค์; tests/e2e เดิมของ ERP รันกับของใหม่
- **ถ้า...** ไฟล์ encoding ไม่ใช่ UTF-8 (TIS-620 ของเว็บไทยเก่า): อ่านเป็น TIS-620 แล้วเขียน UTF-8; ไฟล์หลายพันไฟล์: อ่านทีละไฟล์
  ไม่โหลดทั้งเว็บ; PHP ผสม JavaScript ที่มี `<?php` ข้างใน: แปลงเป็น `<?= ?>` ที่ escape แบบ JS; รหัสผ่านใน `config.php`:
  ย้ายไป `phs.toml` นอก git ไม่คัดลอกลงโค้ด

### พ5 บัญชีไผ่ขึ้นใช้จริง และคู่มือ

- บัญชีไผ่บน PHS + phai-sql ขึ้นแทนของเดิม (phai-erp.monrak.net และใน Phai Suite) เมื่อเจ้านายสั่ง: ย้ายข้อมูลจาก MySQL ลง
  phai-sql ด้วยเครื่องมือ (ทุกแถว นับก่อนนับหลัง ตรวจยอดบัญชี) เก็บของเดิมไว้ ไม่ลบ ย้อนกลับได้
- หน้าจอของ ERP ที่ทำใหม่เป็นเว็บฟอร์มไผ่ (พ3) ทีละหน้า ไม่ใช่ทั้งหมดในครั้งเดียว
- คู่มือของภาษาไผ่ (phai-phs `manual/`) มีบท "เว็บฟอร์มไผ่" และ "ย้ายจาก PHP" ที่เล่าจากการย้าย ERP จริง; docs/web.md ของ Studio มีส่วน F5

## 4. ลำดับและเวลาโดยประมาณ

| ระยะ | ขึ้นกับ | เวลา |
|---|---|---|
| พ1 F5 ใน Phai Web Runtime | - | ครึ่งวัน |
| พ2 `phs::db` | - (phai-data ของ Studio) | 1 วัน |
| พ3 เว็บฟอร์มไผ่ | พ1, พ2 | 2-3 วัน |
| พ4 `phs convert` กับ ERP จริง | พ2, แนวทางของเจ้านาย | 4-6 วัน (57,000 บรรทัด) |
| พ5 ERP ขึ้นใช้จริง และคู่มือ | พ3, พ4, คำสั่งของเจ้านาย | 2-3 วัน |

## 5. ที่ต้องให้เจ้านายตัดสิน

1. ชื่อโปรเจกต์ใหม่ "เว็บฟอร์มไผ่" และชื่อ Platform "เว็บ (PWA)" ใน Build ใช้ได้ไหม
2. เว็บฟอร์มไผ่เป็น post กลับเซิร์ฟเวอร์ (ข้อเสนอ: ทำงานได้โดยไม่มีสคริปต์ ปลอดภัย ง่าย) หรือให้เป็น WebAssembly ที่คุยกับ
   PHS เป็น API (ทำได้ทีหลังด้วยฟอร์มชุดเดิม)
3. แนวทางของเจ้านายในการย้าย Phai ERP เป็น PHS + phai-sql, และ ERP ใหม่อยู่ที่ไหน (repository เดิมหรือใหม่)
4. พ1 อาจต้องเพิ่ม reload ใน Phai Web Runtime (phai-browser): ให้ Studio's session แก้ใน phai-browser ได้ไหม
