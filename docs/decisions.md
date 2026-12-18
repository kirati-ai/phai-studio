# Phai Studio: decisions

การตัดสินใจพร้อมวันที่และคำของเจ้านายที่ย้ายออกจาก blueprint ของ Studio คำต่อคำ เพิ่มต่อท้ายอย่างเดียว (กติกา "A blueprint is the design only", D:\Project.Rust\CLAUDE.md)
แต่ละข้อบอกวันที่ คำเดิม และส่วนของ blueprint ที่มันเปลี่ยน

## 2026-12-15: ย้ายจาก docs/phs_blueprint.md (Studio's session ตามคำเจ้านาย)

เจ้านาย 2026-12-15: "ให้ไล่แก้ blueprint แต่ละ project ที่มีเจ้านายสั่ง หรือ boss บอก ออกให้หมด และปรับให้ไม่ให้ขัดกันในแต่ละ blueprint"
phs_blueprint เหลือแค่ส่วนของ Studio (blueprint-conflicts.md: "phai-studio/docs/phs_blueprint.md ให้รวมเข้า phai-phs แล้วใน Studio เหลือแค่ลิงก์");
แบบของการแปลง PHP ย้ายไป phai-phs `docs/convert-blueprint.md` (ข้อ 2.1, 2.2) ข้อตัดสินที่ใช้: ข้อ 8 (หน้า .phs สองแบบ), ข้อ 9 (ของแบบ PHP อยู่ในชั้นเข้ากันได้),
ข้อ 3 (ไม่มี AI ใน PHS), ข้อ 17 (สถานะไป HANDOFF), ข้อ 19 (รหัสระยะ: Studio-พ, PHS-ก)

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ1 · คำเดิม:

  > **ทำแล้ว 2026-12-13** โดยเปลี่ยนตามเจ้านาย: ภาษาอยู่บนหัว `.phj` (`language`) New Project ให้เลือกภาษาก่อน แทนตัวเลือก
  > "เว็บ (PWA)" ใน Build > Platform; reload ไม่ต้องแก้ phai-browser (หน้าของ phs dev โหลดตัวเองอยู่แล้ว ข้อ 4 ในส่วน 5 จึงตกไป);
  > ความผิดของ `.phs` ขึ้นใน Error List เพิ่มจากที่เขียนไว้ เทสต์จริง `a_site_opens_in_phai_web_runtime_and_reloads_itself`

- **-** · เดิมอยู่ที่ phs_blueprint.md พ1 (reload ใน phai-browser) · คำเดิม:

  - **บันทึกแล้วหน้าโหลดใหม่:** phs dev build ใหม่เองอยู่แล้ว เพิ่มคำสั่ง reload ให้หน้าต่าง (phai-webview `Command::Reload`
    ถ้ายังไม่มีก็เพิ่มที่ wire ของ phai-webview และ Runtime ใน phai-browser: งานข้ามไป phai-browser ต้องบอกเจ้านายก่อน)

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ2 (SSH) · คำเดิม:

  > **SSH (เจ้านาย: "Copy phai-ssh into phai-phs"):** phai-ssh คัดลอกเข้า phai-phs แบบเดียวกับ phai-crypto, phai-data มี
  > `net::set_ssh` ให้โปรแกรมให้ SSH ของตัวเอง phs-db ให้ phai-ssh ฉบับของ phai-phs; ที่อยู่รับ `?ssh=user@host&ssh_key_file=...`

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ2 (หาสาเหตุ) · คำเดิม:

  > **หาสาเหตุแล้ว (เจ้านาย: "Find the cause"):** phai-data ส่งคำขอเป็นหลายท่อน: MySQL เขียนหัว 4 ไบต์แล้วค่อยเนื้อ และปิด statement

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ2 (ที่เหลือ) · คำเดิม:

  > **ที่เหลือทำแล้ว 2026-12-13 (เจ้านาย: "ทำ พ2 ที่เหลือต่อเลย"):**

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ2 (PostgreSQL) · คำเดิม:

  > - **ยังไม่ได้:** PostgreSQL จริง (ต้องให้เจ้านายสร้างผู้ใช้ทดสอบ: รหัสผ่าน postgres เป็นของเจ้านาย); phai-sql บอกชื่อคอลัมน์ตอนจบ query

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ3 · คำเดิม:

  > **ทำแล้ว 2026-12-13 (เจ้านาย: "ทำ พ3 ต่อเลย")** ใช้ข้อเสนอในข้อ 5 ข้อ 1 และ 2: ชื่อ "เว็บฟอร์มไผ่" และกดปุ่มแล้วส่งกลับเซิร์ฟเวอร์
  > (เจ้านายแก้ได้) รายละเอียดใน docs/phaiform.md "เว็บฟอร์มไผ่"

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ3 (ส่วนที่เหลือ) · คำเดิม:

  > - **ส่วนที่เหลือ ทำแล้ว 2026-12-13 (เจ้านาย: "ทำต่อ"):**

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ3 (ยังไม่ได้) · คำเดิม:

  > - **ยังไม่ได้:** ไม่มีสคริปต์ช่วยไม่ให้กระพริบ; คำแปล `.pht`; หน้าตาใน designer ของ Studio ยังวาดแบบ Phai OS; PostgreSQL
  >   ยังไม่ได้ลองจริง (รอผู้ใช้ทดสอบจากเจ้านาย); grid ที่ไม่ผูกยังแก้บนหน้าไม่ได้

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 · คำเดิม:

  > **เริ่ม 2026-12-13 (เจ้านาย: "ทำ พ4 ต่อเลย", "ฉันอยากทำ tools สำหรับ convert php เป็น phs และ database เป็น phai sql ด้วย",
  > "php มันมีหลาย platform มาก ต้องมีให้เลือก platform ด้วยนะ ซึ่ง phai erp ไม่มี platform เป็น pure php")**

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 (ลำดับแพลตฟอร์ม) · คำเดิม:

  > - **ลำดับ (เจ้านาย 2026-12-13: "ลองเอา pure php และ yii ก่อน ส่วนตัวอื่น ค่อยเพิ่มเติมทีหลัง ถ้ามีเสียงเรียกร้อง"):**
  >   `pure` (บัญชีไผ่ คือตัวพิสูจน์) และ `yii` (Yii 2: controller/action, view, ActiveRecord, `Yii::$app->request`) ก่อน;
  >   Laravel, CodeIgniter, Symfony, WordPress และตัวอื่น ทำเมื่อมีคนขอ (ตัวดูเองยังบอกชื่อได้ทุกตัว แล้วบอกว่ายังไม่มีชั้นของมัน)

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 (จุดที่แปลงเองไม่ได้) · คำเดิม:

  > - **จุดที่แปลงเองไม่ได้: บอกว่า "จุดนี้ต้องดู" พร้อม code** (เจ้านาย 2026-12-13: "คนไม่ดูเลย ทำได้ไหม", แล้ว "เราก็แจ้งเขาไปว่า
  >   จุดนี้ต้องดูนะ เอา code มาแสดง เท่านั้นก็พอ"): ตัวแปลงทำเองทุกที่ที่ทำได้ ที่เหลือแต่ละจุดแสดงไฟล์ บรรทัด ว่าเป็นอะไร และ code
  >   PHP ของบรรทัดนั้น (`phs convert`) หรือ code ของ procedure / view ที่ phai-sql ไม่รับ (`phs convert-db`) ไม่มากกว่านั้น

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 ก3 · คำเดิม:

  > - **ก3 หน้าจอ (แผน 2026-12-13, เจ้านาย: "Go on to ก3 first"):** สำรวจ `views/` ของบัญชีไผ่ 288 ไฟล์ด้วยตัวอ่านของ ก1:

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 ก3 (เวลา) · คำเดิม:

  >   **เวลา** (เจ้านาย: "น่าจะมีเวลาที่จะ convert เสร็จด้วยน่าจะดี"): จบแล้วบอกเวลาที่เสร็จและใช้ไปเท่าไร ทั้งบนจอและท้าย `CONVERT.md`;

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 ก4 · คำเดิม:

  > - **ก4 class และ logic (แผน 2026-12-13, เจ้านาย: "Go on to ก4"):** สำรวจ `src/` ของบัญชีไผ่ 213 ไฟล์ 30,449 บรรทัดด้วยตัวอ่านของ ก1:

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 ก4.2 · คำเดิม:

  >      **เสร็จ 2026-12-13** (เจ้านาย: "Go on to ก4.2"): phai-phs `crates/phs/src/php/` `re.rs` (regex ของเราเอง: backtracking

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 ก4.2 (ตัวแปลงเป็นฟอร์ม) · คำเดิม:

  >      **ตัวแปลงเป็นฟอร์มใน Studio** (เจ้านาย: "เขียนเป็น form ไว้เป็น tools ด้วยนะ"): Tools > Convert a PHP Site... (แปลงเว็บ PHP...)

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 ก4.3 · คำเดิม:

  >      **แผนที่ทำจริง (2026-12-13, หลังสำรวจ; เจ้านายแก้ได้):** ไม่เขียน route ของ ERP เป็นหน้า แต่ให้ **ทางเข้าของเว็บเองทำงาน**
  >      (`public/index.php` → `App::run()` → Router ของมันที่อ่าน attribute ด้วย Reflection → controller → `View::render`) แล้ว
  >      **phs เป็น PHP ให้มัน** เหตุ: สิ่งที่ Router ของ ERP ทำ (ตรวจสิทธิ์จาก `#[Program]` `#[Action]` `#[Guest]`, `Validator` เติม object
  >      จาก body, route ของ `Resource` แบบ CRUD, `/print` เป็น PDF, หน้า error ตามว่าเรียกจาก API หรือหน้าเว็บ, CSRF, ภาษาจาก cookie)
  >      เป็น code ของเว็บที่แปลงแล้วอยู่แล้ว: เขียนเป็นหน้าคือเขียนของ ERP ใหม่ด้วยมือ (ผิดได้ ไม่ใช่ "pure"). PHP ล้วนทุกเว็บมีแบบนี้

- **-** · เดิมอยู่ที่ phs_blueprint.md พ4 (ที่อยู่ของ ERP ที่แปลงแล้ว) · คำเดิม:

  > - ผลของบัญชีไผ่ที่แปลงแล้ว: ข้อเสนอ `D:\Project.Rust\phai-erp` (โปรเจกต์ Rust ใหม่; เจ้านายแก้ได้) ไม่เขียนลงที่เก็บ phai-erp เดิม

- **2026-12-13** · เดิมอยู่ที่ phs_blueprint.md พ4 (ตัวพิสูจน์คือ ERP จริง) · คำเดิม:

  - **ตัวพิสูจน์คือ Phai ERP ของจริง** (เจ้านาย 2026-12-13: "พ4 และ พ5 << ใช้ phai erp ของจริงเลย", "ฉันมีแนวทางที่จะเปลี่ยน
    เป็น phs + phai sql อยู่แล้ว") ไม่ใช่เว็บเล็กก่อน: บัญชีไผ่ย้ายเป็น **PHS + phai-sql** ทั้งระบบ **ตามแนวทางของเจ้านาย**
    (ยังไม่ได้เขียนไว้ในไฟล์ที่ผมเห็น: เมื่อเจ้านายเล่า จดลงที่นี่ก่อนเริ่ม พ4)
    - เป็น repository ของมันเอง: session ของ Studio อ่านได้ ไม่แก้ที่นั่น ผลของการแปลงไปอยู่ที่ใหม่ (ที่ไหน ชื่ออะไร เจ้านายบอก)

- **-** · เดิมอยู่ที่ phs_blueprint.md พ5 · คำเดิม:

  - บัญชีไผ่บน PHS + phai-sql ขึ้นแทนของเดิม (phai-erp.monrak.net และใน Phai Suite) เมื่อเจ้านายสั่ง: ย้ายข้อมูลจาก MySQL ลง
    phai-sql ด้วยเครื่องมือ (ทุกแถว นับก่อนนับหลัง ตรวจยอดบัญชี) เก็บของเดิมไว้ ไม่ลบ ย้อนกลับได้

- **-** · เดิมอยู่ที่ phs_blueprint.md ข้อ 4 (ลำดับและเวลา) · คำเดิม:

  | พ4 `phs convert` กับ ERP จริง | พ2, แนวทางของเจ้านาย | 4-6 วัน (57,000 บรรทัด) |
  | พ5 ERP ขึ้นใช้จริง และคู่มือ | พ3, พ4, คำสั่งของเจ้านาย | 2-3 วัน |

- **-** · เดิมอยู่ที่ phs_blueprint.md ข้อ 5 ที่ต้องให้เจ้านายตัดสิน (ทั้งส่วน: ข้อ 1, 2 ใช้ตามข้อเสนอตั้งแต่ พ3; ข้อ 4 ไม่ต้องแล้วเพราะหน้าของ phs dev โหลดตัวเอง; ข้อ 3 ที่อยู่ของ ERP ยังเปิดอยู่) · คำเดิม:

  ## 5. ที่ต้องให้เจ้านายตัดสิน

  1. ชื่อโปรเจกต์ใหม่ "เว็บฟอร์มไผ่" และชื่อ Platform "เว็บ (PWA)" ใน Build ใช้ได้ไหม
  2. เว็บฟอร์มไผ่เป็น post กลับเซิร์ฟเวอร์ (ข้อเสนอ: ทำงานได้โดยไม่มีสคริปต์ ปลอดภัย ง่าย) หรือให้เป็น WebAssembly ที่คุยกับ
     PHS เป็น API (ทำได้ทีหลังด้วยฟอร์มชุดเดิม)
  3. แนวทางของเจ้านายในการย้าย Phai ERP เป็น PHS + phai-sql, และ ERP ใหม่อยู่ที่ไหน (repository เดิมหรือใหม่)
  4. พ1 อาจต้องเพิ่ม reload ใน Phai Web Runtime (phai-browser): ให้ Studio's session แก้ใน phai-browser ได้ไหม

## 2026-12-15: ข้อที่ blueprint ของหลายโปรเจคขัดกัน (Studio's session ตามคำเจ้านาย)

เจ้านายตอบ "ตามเสนอ" (รายการเต็ม: `D:\Project.Rust\blueprint-conflicts.md` ข้อ 21-25)

| วันที่ | ข้อตัดสิน (คำของเจ้านาย: "ตามเสนอ") | ส่วนที่เปลี่ยน |
|---|---|---|
| 2026-12-15 | **TLS 1.2 ฝั่งขอ:** phai-tls ของ phai-os ได้ TLS 1.2 ฝั่งขอ (rd.go.th ต้องใช้) ยกจากสำเนาของ phai-phs แล้วแก้ เข้าใบรองรับ (RFC 5246) ฝั่งเซิร์ฟเวอร์คง 1.3 เท่านั้น phai-phs ใช้ของ phai-os ชุดเดียว | blueprints.md (Phai OS: เจ้าของ) |
| 2026-12-15 | **ไอคอน:** Phai Studio เป็นเจ้าของไอคอนทั้งตระกูล รวมชุดของระบบ `phai-icon` และไฟล์ไอคอนของ phai-os ย้ายมา Studio | ใหม่: docs/icons.md (ยกมาจาก phai-os blueprint 2.7 และ phai-os docs/icons.md; ข้อตัดสินเดิมของชุดนี้คือ phai-os decisions.md 7.1 ข้อ 12-15 และ 2026-12-05 เครื่องหมายต้นไผ่); blueprints.md (Studio, ตารางเจ้าของ) |
| 2026-12-15 | **เครื่องยนต์ของเบราว์เซอร์:** blueprint ของ phai-browser (`docs/blueprint-rust.md`) เป็นที่เดียวที่บอก blueprint อื่นลิงก์ไปเท่านั้น | blueprints.md (Phai Browser, ตารางเจ้าของ: เครื่องยนต์เว็บ) |
| 2026-12-15 | **หน้าต่างตัวแปลง PHP:** หน้าต่างเดียวของ Studio (`apps/studio/src/php_convert.phf`) apps/phai-converter ของ phai-phs ใช้ฟอร์มนั้นแทนหน้าต่างของตัวเอง | phs_blueprint.md Studio-พ4; blueprints.md (Studio, PHS, ตารางเจ้าของ) |
| 2026-12-15 | **ERP ที่แปลงแล้ว:** อยู่ใน repository ใหม่ชื่อ phai-erp (สร้างทีหลัง เมื่อเจ้านายสั่งเริ่ม) ปิดข้อที่ค้าง "ERP ใหม่อยู่ที่ไหน" ของ phs_blueprint ข้อ 5 ข้อ 3 เดิม | blueprints.md (บัญชีไผ่, ตารางเจ้าของ); phs_blueprint.md Studio-พ5 |
| 2026-12-15 | (แก้ข้อความค้าง ตาม blueprint-conflicts.md ข้อ 7) phai-display วาดเฉพาะกรอบหน้าต่างและการจัดหน้าต่าง | blueprints.md (Phai OS: เจ้าของ, ตารางเจ้าของ) |

## 2026-12-16: phai-gzip ย้ายมา Studio (phai-browser's session ตามคำเจ้านาย)

| วันที่ | ข้อตัดสิน | ส่วนที่เปลี่ยน |
|---|---|---|
| 2026-12-16 | **การบีบอัด:** `phai-gzip` (DEFLATE, zlib, gzip ทั้งสองทาง; อ่าน Brotli และ Zstandard) ย้ายจาก phai-os มาเป็น crate ของ Studio แบบเดียวกับ phai-icon (2026-12-04) phai-os และ Phai Browser อ่านทาง path; phai-pack เลิกใช้ miniz_oxide, phai-icon และ phai-ui ใช้ crc32/adler32/deflate ชุดเดียวนี้ คำเจ้านาย: "ย้าย phai-gzip กับ phai-image ไป Studio เลย" (phai-image ตามมาโดย session ของมัน) | blueprints.md (ตารางเจ้าของ: การบีบอัด) |
| 2026-12-16 | **การอ่านรูป:** `phai-image` (PNG และ APNG, JPEG, GIF, WebP ทั้ง lossless lossy alpha และภาพเคลื่อนไหว; อ่านทิศของ EXIF และ ICC) ย้ายจาก phai-os มาเป็น crate ของ Studio อ่าน phai-gzip ข้างกัน phai-os และ Phai Browser อ่านทาง path คำเจ้านายเดียวกัน: "ย้าย phai-gzip กับ phai-image ไป Studio เลย" | blueprints.md (ตารางเจ้าของ: การอ่านรูป) |
| 2026-12-16 | **PictureBox อ่านรูปด้วย phai-image ไม่ผ่าน WIC ของ Windows แล้ว:** phai-image เพิ่มตัวอ่าน BMP, ICO/CUR, TIFF (LZW, Deflate, PackBits, JPEG, CCITT G3/G4) และ DDS (BC1-BC3) ก่อน ตรวจทีละไฟล์กับพิกเซลที่ WIC ถอด; ตัวเขียน PNG ย้ายจาก phai-icon มาที่ phai-image (phai-icon/png.rs เหลือเป็นทางผ่านให้ phai-browser, phai-office) WIC เหลือในส่วน Windows ของ phai-ui เฉพาะสิ่งที่ phai-image ยังอ่านไม่ได้ (JPEG XR รอสเปก ITU-T T.832 ที่ต้องดาวน์โหลด, RAW, JPEG XL, HEIF จาก Store) คำเจ้านาย: "ให้ phai-image ทำทั้งสองข้อเลย" | phai-ui/src/picture.rs, docs/vs-features.md |
| 2026-12-16 | **JPEG XR อ่านด้วย phai-image:** ตัวอ่านเขียนจากสเปก ITU-T T.832 (06/2019) ใน `crates/phai-image/src/jxr/` ตรวจกับ Windows ทีละไฟล์ (43 ไฟล์ที่ตัวเข้ารหัสของ Windows เขียน) PictureBox ไม่ส่ง JPEG XR ให้ WIC อีก สิ่งที่ยังไม่อ่าน (HDR: half, float, fixed point, RGBE) เปิดเป็นว่างพร้อม error ไม่ผ่าน Windows; ที่สเปกให้เลือกเอง (การขยายสี 4:2:x) และที่ข้อความสเปกกับ Windows ต่างกัน (ทิศทำนาย HP จาก LP ก่อน dequantize) ทำตาม Windows เพื่อให้ไฟล์ที่มีอยู่ได้พิกเซลเดียวกัน; RAW, JPEG XL, HEIF ยังผ่าน WIC รอเจ้านายตัดสิน คำเจ้านาย: "อนุญาตโหลด ITU-T T.832 ได้เลย", "jpeg-xr << เอาไปเขียนไว้ใน studio ด้วยนะ" | docs/jpeg-xr.md, phai-ui/src/picture.rs, docs/vs-features.md |
| 2026-12-16 | **JPEG XR ช่วงสว่างกว้าง (HDR) และ n ช่อง อ่านด้วย phai-image:** half, float, fixed point, RGBE และ 3-8 ช่อง ค่าทุกตัวตรงกับ Windows (33 ไฟล์ใหม่) แสดงเป็น 8 บิตโดยตัดที่ขาวแล้วใส่เส้น sRGB ตามความหมายในสเปก (scRGB) ไม่ทำตาม Windows ที่บีบช่วงแสงเฉพาะแบบ 4 ช่อง (รูปเดียวกันได้ภาพต่างกันตามวิธีเก็บ); n ช่องอ่านอย่าง Windows (3 เป็น RGB, 4 ขึ้นไปเป็น CMYK); ที่ยังไม่อ่านคือผลแบบ YCC (Windows ไม่อ่าน ไม่มีอะไรให้เทียบ) คำเจ้านาย: "ทำ JPEG XR แบบ HDR ต่อเลย" (แก้ข้อ "สิ่งที่ยังไม่อ่าน" ของแถวก่อน) | docs/jpeg-xr.md, phai-ui/src/picture.rs |
| 2026-12-16 | **JPEG XR ผลแบบ YCC อ่านด้วย phai-image:** ทำเป็น RGB ตาม PTM_COLOR_INFO ของไฟล์ (matrix และช่วง, A.7.21); ไฟล์ที่ไม่บอก ใช้ BT.601 เต็มช่วงแบบ JPEG (สเปกไม่กำหนดค่าเริ่มต้น เป็นทางเลือกของ Phai เจ้านายแก้ได้); BT.2020 constant luminance และ ICtCp ยังปฏิเสธ คำเจ้านาย: "อ่านต่อเลย" (แก้ข้อ "ที่ยังไม่อ่าน" ของแถวก่อน) | docs/jpeg-xr.md |
| 2026-12-16 | **HDR ของ JPEG XR แสดงแบบ tone mapping เป็นค่าเริ่มต้น:** ต่ำกว่าจุดหัก 0.75 ไม่เปลี่ยน เหนือนั้นม้วนเข้าหาขาวด้วยไหล่ Reinhard แบบขยายถึงส่วนที่สว่างที่สุดของรูป (เปอร์เซ็นไทล์ 99.9) ไม่เพี้ยนสี; รูปที่ไม่เกินขาวเหมือนเดิม; แบบตัดที่ขาวยังเลือกได้ (`Hdr::Clip`) จุดหักและวิธีเป็นทางเลือกของ Phai เจ้านายปรับได้ คำเจ้านาย: "ทำ tone mapping ของ HDR ต่อเลย" (แก้ข้อ "ตัดที่ขาว" ของแถว HDR) | docs/jpeg-xr.md |
| 2026-12-16 | **phai-image จัดการสีตามโปรไฟล์ ICC เป็นค่าเริ่มต้น:** `decode`, `decode_with`, `frames` เปลี่ยนสีเป็น sRGB ตามโปรไฟล์ ICC ของไฟล์ (ICC.1:2022, relative colorimetric, A2B0) หรือ chunk สีของ PNG (cICP, iCCP, sRGB, gAMA กับ cHRM ตามลำดับของสเปก); `decode_stored` ให้สีตามที่เก็บ; gAMA 1/2.2 ที่ไม่มีสีหลักอื่นนับเป็น sRGB อย่างเบราว์เซอร์ (ทางเลือกของ Phai); ตารางหาค่าแบบ tetrahedral อย่างเครื่องจัดการสีทั่วไป (สเปกไม่กำหนดวิธี); จอถือเป็น sRGB คำเจ้านาย: "งั้นทำให้จบๆ" (ลำดับ: tone mapping, ICC, JPEG XL, AVIF/HEIF, RAW) | docs/colour.md |
| 2026-12-17 | **DNG (รูปดิบจากกล้อง) อ่านด้วย phai-image:** ทำตามขั้นตอนของสเปก DNG 1.7.1.0 (Adobe) ทั้งหมด: ค่าดิบ (ไม่บีบ, lossless JPEG จาก T.81 ภาคผนวก H, deflate, ทศนิยม, lossy JPEG), opcode 1-14, linearization, ระดับดำ/ขาว, เติมสี, ตัด, สีตามโปรไฟล์ของกล้อง (บท 6: matrix, ForwardMatrix, HueSatMap, LookTable, GainTableMap, ProfileToneCurve) แล้วเป็น sRGB; ทำไม่ได้ก็ใช้รูปตัวอย่างในไฟล์ ทางเลือกของ Phai ที่สเปกเปิดไว้: เติมสี Bayer แบบ Malvar-He-Cutler (แบบอื่นเฉลี่ยเพื่อนบ้าน), ไม่มีเส้น tone ในไฟล์ก็ไม่ใส่ (สีตรงตามค่าที่วัด), ขอบรูปต่อเป็นเส้นตรง; ไม่มีโปรแกรมอ้างอิงจึงตรวจแบบย้อนขั้นตอน (รูปที่รู้ค่า → ค่าดิบ 16 แบบ → อ่านกลับ) RAW ของยี่ห้อกล้องเอง (ไม่มีสเปกเปิด) และ DNG ที่บีบด้วย JPEG XL ยังผ่าน WIC บน Windows คำเจ้านาย: "งั้นทำให้จบๆ", "ไม่ต้องถามอีก" (ข้อ RAW ของแถว 2026-12-16 "ยังผ่าน WIC") | docs/dng.md, phai-ui/src/picture.rs |
| 2026-12-17 | **ตัวถอด AV1 ย้ายจาก phai-os (phai-video) มาเป็น crate `phai-av1` ของ Studio:** ยกมาทั้งชุดไม่เขียนใหม่ (สเปก AV1 ของ AOMedia, SIMD SSE2 ที่ตรวจ CPU ก่อน, film grain, เธรด) เพิ่มเฉพาะเลขสี H.273 ใน `Frame` ให้ AVIF แปลงสีได้ถูก; เทสต์อ่าน IVF/Matroska และ MD5 เองเพราะ Studio พึ่ง phai-os ไม่ได้; ตรงทุกเฟรมกับ libaom 242/242 ชุด (611 เฟรม); phai-video อ่านผ่าน path แบบเดียวกับ phai-image คำเจ้านาย: "ย้ายมาเลย", "ให้ phai-image เริ่ม AVIF เลย" | crates/phai-av1, phai-os crates/phai-video |
| 2026-12-17 | **AVIF อ่านด้วย phai-image (ผ่าน phai-av1):** ตามสเปก AVIF 1.2 และ AV1-ISOBMFF ของ AOMedia กับกล่องของ 14496-12 (ยกตัวอ่านกล่องจาก phai-audio): รายการรูป, grid, alpha และ `prem`, `nclx`/ICC, `clap`/`irot`/`imir` ตามลำดับ `ipma`, `tmap` ใช้รูปฐาน, `altr`, `avis` เฟรมแรก; HDR (PQ, HLG) เป็นแสงที่ขาว 203 cd/m² (BT.2408) แล้ว tone mapping ตัวเดียวกับ JPEG XR (ย้ายไป `src/hdr.rs`) ทางเลือกของ Phai: matrix constant luminance แสดงด้วยแบบ non-constant (ไฟล์ติดป้ายผิดมีจริง), ขยายสีแบบเส้นตรงตาม `chroma_sample_position`; อ่านไฟล์ทดสอบของ AOMedia ได้ทั้ง 172 ไฟล์ (Netflix SDR lossless และ 4:4:4 ตรงทุกพิกเซล); PictureBox ไม่ส่ง AVIF ให้ WIC อีก คำเจ้านาย: "ให้ phai-image เริ่ม AVIF เลย" | docs/avif.md, phai-ui/src/picture.rs |
| 2026-12-17 | **PNG แบบ HDR (cICP PQ, HLG) อ่านด้วย phai-image:** ตัวอย่าง 16 บิตทำเป็นแสงที่ขาว 203 cd/m² แล้ว tone mapping เป็น sRGB ด้วย `hdr::to_srgb` ตัวเดียวกับ AVIF; cICP แบบนี้ชนะ iCCP ตามลำดับของ PNG (เดิมหลีกทางให้ iCCP เพราะยังอ่านไม่ได้) เจอระหว่างทำ AVIF แก้ตามกฎ "เจอแล้วแก้" (แก้ข้อ "cICP แบบ HDR" ใน "ที่ยังไม่ทำ" ของแถว 2026-12-16 การจัดการสี) | docs/colour.md |
| 2026-12-17 | **ตัวถอด HEVC (H.265) ของไผ่เอง: crate `phai-hevc` ของ Studio:** เขียนจากสเปก ITU-T H.265 (V11, 01/2026) ไม่ดูโค้ดของใคร (ไม่ใช่ libde265, ffmpeg, HM) ยกเครื่อง CABAC และตัวอ่านบิตจาก H.264 ของ phai-video (สเปกสองตัวใช้ตารางเดียวกัน); ขั้นแรกถอดภาพ intra ทุกแบบ (ภาพนิ่ง, HEIC, เฟรมหลัก) ตรวจกับชุดทดสอบ HEVC_v1 ของ ITU 147 ชุด: 364 ภาพ intra ตรงกับ SEI hash ทุกภาพ และ 10 ชุดที่เป็น intra ล้วนตรงกับ MD5 ทั้งเรื่อง; ภาพ P/B ปฏิเสธเป็น Unsupported รอ phai-video ทำต่อที่นี่ คำเจ้านาย: "ทำ HEIC ต่อเลย (ตัวถอด HEVC เขียนจากสเปก ITU-T H.265 ...)", "ทำเลย" | docs/hevc.md, crates/phai-hevc |
| 2026-12-17 | **HEIC อ่านเองใน phai-image ไม่ผ่าน Windows:** ใช้ตัวอ่าน HEIF ตัวเดียวกับ AVIF (ไม่ทำตัวที่สอง) เพิ่มรายการ `hvc1` (ถอดด้วย phai-hevc), `jpeg`, `iden`, `iovl` และ grid ของรายการเหล่านั้น; PictureBox ไม่ส่ง HEIC ให้ WIC อีก (ส่วนเสริม HEVC ของ Windows เปิดไฟล์ทดสอบของ Nokia ได้ 1 ใน 63 ไฟล์ในเครื่องนี้); ไฟล์ทดสอบที่เก็บใน git สร้างจากรูป PCM ที่ `phai_hevc::writer` ของเราเขียน (ไฟล์ของ ITU และ Nokia อ่านจากนอก git) คำเจ้านาย: "ทำ HEIC ต่อเลย", "ทำเลย" | docs/heic.md, crates/phai-image/src/avif, crates/phai-hevc/src/writer.rs |
| 2026-12-17 | **Studio ติดตั้ง Rust ให้เอง ทั้งสองระบบ:** ดาวน์โหลดได้สองแบบ (1) Studio อย่างเดียว สำหรับเครื่องที่มี Rust แล้ว (2) Studio รวม Rust ไว้ในตัว (bundle) ติดตั้งได้แม้ไม่มีเน็ต; ตัวติดตั้งบน Linux ติดตั้ง Rust ก่อนแล้วจึงติดตั้ง Studio (ตัวจัดการแพ็กเกจของ distro เมื่อรุ่นใหม่พอ ไม่เช่นนั้น rustup แบบ minimal ในโฟลเดอร์ของผู้ใช้); setup.exe บน Windows ติดตั้ง Rust เมื่อเครื่องยังไม่มี (linker ของ Microsoft แจกเองไม่ได้: ตัวติดตั้งเรียกของ Microsoft ให้); Studio ที่เปิดแล้วไม่เจอ Rust มีปุ่มติดตั้ง คำเจ้านาย: "ถ้าติดตั้ง ตัว studio ก็ให้มันติดตั้ง rust ไปด้วยเลยสิ", "ต้องมีในสคริปติดตั้ง studio", "มีให้ download ทั้ง มี rust, bundle rust, linux ติดตั้ง rust ก่อน" | apps/setup, README.md |
| 2026-12-17 | **ตัวติดตั้งติดตั้ง Rust ก่อน ไม่เก็บ Rust ไว้ที่ไหนเลย** (แทนแถว 2026-12-17 "Studio ติดตั้ง Rust ให้เอง ทั้งสองระบบ"): ดาวน์โหลดระบบละไฟล์เดียว ไม่มีแบบรวม Rust (bundle) ทั้ง Windows และ Linux; เครื่องที่ยังไม่มี cargo ตัวติดตั้งติดตั้ง Rust ก่อนโดยดาวน์โหลดตอนติดตั้ง แล้วจึงติดตั้ง Studio: Linux `install.sh` เป็น root ใช้ตัวจัดการแพ็กเกจของ distro (`apk add rust cargo` บน Alpine, apt, dnf) ไม่เช่นนั้น rustup จาก rust-lang.org (ตรวจ SHA-256); Windows `setup.exe` ดึง rustup-init จาก static.rust-lang.org ตรวจ SHA-256 แล้วรัน ยังตรวจ linker ของ Microsoft และเสนอ Build Tools ของ Microsoft เหมือนเดิม; ไม่มีปุ่มติดตั้ง Rust ใน Studio และ Studio ไม่หา Rust ในโฟลเดอร์ของตัวเอง คำเจ้านาย: "apk add rust cargo << ให้มันไป download เอาซิ ไม่ต้องเอามาเก็บ", "จะไปเอา rust มาเก็บทำไม", "เราแค่ทำสคริปว่า ต้องติดตั้ง rust ก่อน แค่นั้นพอ" | apps/setup, README.md, docs/studio-on-linux.md (Installing Phai Studio and Rust) |
| 2026-12-18 | **build ใหม่ทับ build เก่า: หนึ่งชิ้นเก็บ build เดียว** (`apps/studio/src/sweep.rs`): Cargo ไม่ลบอะไรเอง ชิ้นงาน (library, โปรแกรม, test, build script) ที่ build ใหม่เพราะรุ่น dependency, Rust หรือ flag เปลี่ยน ได้ hash ใหม่และของเก่าค้างข้างกัน (target ของ phai-browser ถึง 88 GB) กติกาของ Studio: ชิ้นเดียวกัน (package, ชนิดและ target, profile, ที่มาของซอร์ส, features, platform ตาม fingerprint ของ Cargo) เก็บตัวใหม่สุด ตัวเก่ากว่าลบเมื่ออายุครบหนึ่งวัน (session อื่นบน Rust อีกรุ่นอาจยังใช้อยู่วันนี้); การรัน build script ลบตามตัว build ของมัน; `incremental/` ที่ไม่ได้เขียนเจ็ดวันลบ; ไม่แตะโฟลเดอร์ที่ Cargo กำลัง build (ถือ `.cargo-lock` ก่อน); fingerprint ที่อ่านไม่ออกเก็บไว้ ทำงานหลัง build ที่ผ่านทุกครั้งใน Studio (project ใหม่ที่สร้างจาก Studio ได้ด้วย), ใน `phai-studio check` กับทุก project ของ workspace (ที่ session build ด้วย cargo เอง) และ `phai-studio sweep FOLDER` ทั้งสองแบบของ Cargo (`build/<package>/<hash>/` ของ 1.100 และ `.fingerprint`/`deps` แบบเดิม) คำเจ้านาย: "ต้องมีกำหนดใน studio ให้ชัดเจน ว่าเวลา build หรือ debug ให้ทับไฟล์เก่า", "รวมทั้ง project ใหม่ๆ ที่เกิดขึ้นจาก studio ด้วย", "เขียนกำหนดใน studio เลยไม่ได้เหรอ" | apps/studio/src/sweep.rs, watch.rs, cargo.rs |
| 2026-12-18 | **build แบบ debug เก็บเลขบรรทัด ไม่เก็บตัวแปรทุกตัว:** `[profile.dev] debug = "line-tables-only"` ใน Cargo.toml ของ Studio, ของ project ใหม่ที่ Studio สร้าง และของทุก project ใน Phai.phw (target เล็กลงราวครึ่ง) `phai-studio check` บอก workspace ที่ยังไม่บอกค่านี้ (ค่าอื่นที่เขียนไว้เป็นทางเลือกของ project); Start Debugging (F5) build โปรแกรมที่รันพร้อมตัวแปร (`--config profile.dev.package."ชื่อ".debug="full"` เฉพาะ package นั้น library ใช้ร่วมกับ build ปกติ) ทำพร้อมกัน: กติกา "หนึ่งชิ้นเก็บ build เดียว" (แถวก่อน) เป็นแบบ "เก็บสิ่งที่ใช้อยู่": build ใหม่สุดของแต่ละชิ้นและทุกอย่างที่มันใช้ (dependency, build script และการรัน) อยู่ ที่เหลืออายุเกินวันลบ จึงเก็บกวาดทั้งต้นเมื่อ profile เปลี่ยน; check กับ clippy ของ crate เดียวกันเป็นฝาแฝด (fingerprint เหมือนกันนอกจากโฟลเดอร์) ไม่ลบกัน คำเจ้านาย: "ทำเลย" | apps/studio/src/sweep.rs, cargo.rs, watch.rs, project.rs, Cargo.toml |
