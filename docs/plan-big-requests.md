# แผนงานใหญ่ที่ยังรอใน requests.md (เขียน 2026-12-06)

เจ้านายสั่ง "Write the plan" หลังทำ phai-os ข้อ 7-11 เสร็จ ไฟล์นี้เป็น **ข้อเสนอให้เจ้านายแก้** ไม่ใช่ข้อตกลง
ข้อที่ต้องให้เจ้านายตัดสินอยู่ท้ายไฟล์ ("ให้เจ้านายตัดสิน") เมื่อแต่ละขั้นเสร็จ ย้ายไปไว้ใน docs/requests.md "ทำแล้ว"

ลำดับที่เสนอ: **ก. เครื่องยนต์เว็บของไผ่ตอนรัน** (คำขอของ phai-browser) ก่อน แล้วค่อย **ข. phai-os ข้อ 1-6**
เหตุผล: ก. ทำให้ทุกโปรแกรมของ Studio เลิกพึ่ง Edge ได้ทั้งบน Windows และ Phai Desktop และเครื่องยนต์ทำงานได้แล้วใน phai-browser
ส่วน ข. ข้อ 5 รอชั้นล่างของ phai-os และข้อ 1-3 ทำไปได้มากแล้ว ทำแทรกได้ทีละชิ้น

## สถานะ ก. (2026-12-06 เย็น, เจ้านาย: "ทำหมดทุก ว เลยจัดมาา")

เจ้านายเลือกตามข้อเสนอทุกข้อ (แยกโปรเซส, ชื่อ, ใช้ WebView2 เมื่อไม่มี runtime, ผมทำ ว3 ใน phai-browser เอง)

| ขั้น | สถานะ | commit |
|---|---|---|
| ว1 phai-counter | เสร็จ (9 เทสต์ + เลขหน้ารายงาน `{page:thai}`) | 8e04c3c |
| ว2 phai-webview | เสร็จ (ภาพผ่าน pipe 253 ภาพ/วินาที จึงไม่ใช้หน่วยความจำร่วม) | c52cba0 |
| ว3 phai-web-runtime | เสร็จ ใน phai-browser (เลขไทย @counter-style postMessage ผ่าน) | phai-browser e6f553d, 2643ce8 |
| ว4 control browser | เสร็จ (โปรแกรมไม่มี feature WebView2 ก็แสดงหน้าได้) | d1500c5 |
| ว5 ติดตั้งครั้งเดียว | เสร็จ (ลองสองโปรแกรม ถอนหนึ่ง อีกตัวใช้ได้) | 021c0d7, phai-browser 735d32a |
| ว6 Run as App | เสร็จ (webtest เปิดในหน้าต่างของตัวเอง) | 040cd86 |
| ว7 Phai Desktop | ฝั่ง Studio เสร็จ: phai-webview phai-surface phai-counter build สำหรับ musl ได้, `phai_webview::rgba` ให้ panel ของฟอร์ม Phai; **ที่ยังติด**: build Servo (runtime) บน Alpine musl ต้องใช้ VM แรม 8 GB ขึ้นไปและดาวน์โหลดแพ็กเกจ (รอเจ้านายอนุญาต) และ phai-app ฝั่ง phai-os ต่อ runtime เข้ากับ panel | - |

รายละเอียดและตัวเลขทั้งหมด: docs/webview.md

---

## ก. เครื่องยนต์เว็บของไผ่ตอนรัน (phai-browser, 2026-12-06)

### สิ่งที่มีอยู่แล้ว (ตรวจ 2026-12-06)

- **phai-browser** (D:\Project.Rust\phai-browser): Servo (MPL 2.0) เป็น library ผ่าน embedding API พร้อม patch ของไผ่
  (`patches/servo` 0001-0012, `patches/stylo`, `patches/webrender`) ตัวขับคือ `crates/phai-browser/src/page.rs` (987 บรรทัด)
  `Page::open`, `load`, `resize`, `tick`, `present`, `eval`, เมาส์ คีย์ cursor ชื่อหน้า ที่อยู่ ฯลฯ
  วาดด้วย `SoftwareRenderingContext` (CPU) หรือการ์ดจอ (`open_on_window`, gpu.rs)
- build Servo ครั้งแรก 46 นาที exe 151 MB (รวม GStreamer) ตัวติดตั้ง `dist/PhaiBrowser-0.1.0-setup.exe` 104 MB
- page.rs พึ่ง `phai_app::wake` (phai-os) ปลุก loop ของหน้าต่าง
- **Studio**: control `browser` ของ phai-ui (`crates/phai-ui/src/browser.rs`, 518 บรรทัด) เป็น Edge WebView2
  แยกไว้หลัง feature `browser` และ `engine::View` อยู่แล้ว API ของโปรแกรม: `browser`, `navigate`, `message`, `url`,
  `reload`, `go_back`, `ready`, `allow_certificate_errors_for`, ข้อความจากหน้าเว็บด้วย `window.chrome.webview.postMessage`
- ตัวแปลงเลข CSS Counter Styles อยู่ใน patch ของ Servo (`patches/servo/0006-css-counters.patch`, ไฟล์ `components/layout/counter_styles.rs`)
- ชื่อ `phai-web` มีแล้วใน Studio: เป็นฟอร์มบนเบราว์เซอร์แบบ WebAssembly/PWA **ใช้ชื่อนี้ซ้ำไม่ได้**

### แนวที่เสนอ: เครื่องยนต์อยู่ในโปรเซสของตัวเอง ใช้ร่วมกันทั้งเครื่อง

เหมือนที่ Edge WebView2 Runtime เป็น: โปรแกรมของผู้ใช้**ไม่ link Servo** แต่คุยกับโปรเซสเครื่องยนต์ที่ติดตั้งครั้งเดียว

```
โปรแกรมที่ทำด้วย Studio                       Phai Web Runtime (ติดตั้งครั้งเดียว)
  control browser (phai-ui)                    phai-web-runtime.exe (Servo + patch ของไผ่)
  crate phai-webview (Phai License 1.1, เล็ก ไม่มี Servo) ⇄  ท่อคำสั่ง + หน่วยความจำร่วมสำหรับภาพ
```

ได้อะไร: (1) โปรแกรมของผู้ใช้ build เร็วเหมือนเดิม ไม่ต้อง build Servo 46 นาที (2) โปรแกรมไม่โตขึ้น 120 MB
(3) หน้าเว็บค้างหรือล้ม โปรแกรมไม่ล้มตาม (4) Servo (MPL 2.0) อยู่แยกเป็นไฟล์ของมัน โปรแกรม MIT ของผู้ใช้ไม่ปนกับสัญญาอื่น
(5) วิธีเดียวกันใช้บน Phai Desktop ได้ เพราะคุยผ่านท่อกับภาพ ไม่ผูกกับ Windows

### ขั้นงาน (แต่ละขั้นมีเทสต์ เสร็จแล้ว commit)

| ขั้น | อะไร | อยู่ repo ไหน | เสร็จเมื่อ |
|---|---|---|---|
| **ว1** | crate `phai-counter` (Phai License 1.1, ไม่มี dependency): ตัวแปลงเลขตามสเปก CSS Counter Styles Level 3 และ "Ready-made Counter Styles" ของ W3C เขียนจากสเปกใหม่ (ไทย ๑ ๒ ๓, ก ข ค, โรมัน, จีน, ญี่ปุ่น ฯลฯ ทุกระบบ cyclic/numeric/alphabetic/symbolic/additive/fixed, range, pad, negative, fallback) | phai-studio | เทสต์เทียบตารางตัวอย่างในสเปกทุกแบบ; ListBox ของ phai-ui และ phai-report (เลขหน้า) ใช้ได้; phai-browser ใช้แทนโค้ดใน patch 0006 ได้ (ขั้นนั้น session ของ phai-browser ทำ) |
| **ว2** | crate `phai-webview` (Phai License 1.1): **ข้อตกลงระหว่างโปรแกรมกับเครื่องยนต์** คำสั่ง (เปิดหน้า, ขนาด, scale, เมาส์ ล้อ คีย์ IME, ย้อน/ไป/โหลดใหม่, รัน script, ส่งข้อความเข้าหน้า) เหตุการณ์ (ภาพใหม่, ที่อยู่, ชื่อ, กำลังโหลด, cursor, ข้อความจาก `postMessage`, ขอเปิดหน้าต่างใหม่, alert/confirm/select, ดาวน์โหลด) ภาพส่งทางหน่วยความจำร่วม (สองบัฟเฟอร์สลับกัน) คำสั่งเป็นข้อความเล็กในท่อ | phai-studio | เทสต์ด้วย "เครื่องยนต์ปลอม" ในเทสต์ (วาดสีตามที่อยู่ ส่งข้อความกลับ) ครบทุกคำสั่ง; เอกสาร `docs/webview.md` เป็นสเปกให้ phai-browser |
| **ว3** | `phai-web-runtime`: โปรเซสเครื่องยนต์ อ่านคำสั่งตาม ว2 ขับ Servo ด้วย page.rs (ย้ายส่วนที่ไม่ใช่หน้าต่างของ browser ออกมา แทน `phai_app::wake` ด้วยการปลุกผ่านท่อ) ใส่ `window.chrome.webview.postMessage` ให้หน้าเว็บ (โปรแกรมเดิมไม่ต้องแก้) | **phai-browser** (Servo build อยู่ที่นั่น) ผมเขียนคำขอลงที่นั่นให้ session ของ phai-browser ทำ หรือเจ้านายสั่งให้ผมทำเอง | เปิดหน้าทดสอบที่มีเลขไทยกับ `@counter-style` ได้ถูก; วัดและจดตัวเลข: เวลาเปิดหน้าแรก, หน่วยความจำ, เวลาต่อเฟรมที่ 1280×800 |
| **ว4** | control `browser` ของ phai-ui ใช้เครื่องยนต์ของไผ่: `engine::View` ตัวที่สองผ่าน `phai-webview` (feature `phai-engine` เบา ไม่มี Servo) API เดิมทุกตัว designer เหมือนเดิม | phai-studio | ฟอร์มตัวอย่างที่มี `browser` เปิดหน้าเลขไทยได้บน Windows **ที่ถอด WebView2 ออก**; เทสต์เดิมของ browser ผ่านทั้งสองเครื่องยนต์ |
| **ว5** | ติดตั้งเป็นของกลาง: ตัวติดตั้ง Phai Web Runtime (phai-pack/phai-setup ที่มีอยู่) ลงที่เดียว `%ProgramFiles%\Phai\WebRuntime\<รุ่น>` บอกที่อยู่ในรีจิสทรี โปรแกรมหาเจอเอง; Publish ของ Studio มีช่อง "ต้องใช้ Phai Web Runtime" ตัวติดตั้งของโปรแกรมถามและติดตั้งให้ถ้ายังไม่มี (จากไฟล์ที่แนบไว้ ไม่โหลดเองเงียบๆ) | phai-studio (ตัวติดตั้ง) + phai-browser (ตัว runtime) | ติดตั้งสองโปรแกรมแล้วมี runtime ชุดเดียว; ถอนโปรแกรมหนึ่ง อีกโปรแกรมยังใช้ได้ |
| **ว6** | โหมด app: โปรแกรมแบบเว็บของ Studio (`[package.metadata.phai-web]`) เปิดในหน้าต่างของไผ่เอง `phai-web-runtime --app URL` (ไม่มีแถบที่อยู่ มีไอคอนและชื่อของโปรแกรม); Studio มี "Run as App" ข้าง Run in Browser | phai-studio + phai-browser | โปรแกรมเว็บตัวอย่าง (webtest) เปิดเป็นหน้าต่างของมันเองบนเครื่องที่ไม่มีเบราว์เซอร์อื่น |
| **ว7** | บน Phai Desktop: runtime รันบน Alpine (musl) ภาพส่งให้ phai-display ผ่านท่อเดียวกัน | phai-browser + phai-os | ติดอยู่ที่ phai-browser ขั้น 4 (build Servo บน musl ต้องใช้ VM 8 GB ขึ้นไป) |

**เสร็จทั้งก้อนเมื่อ** (ตามคำขอ): ฟอร์มที่มี control `browser` เปิดหน้าที่มีรายการเลขไทยและ `@counter-style` ได้ถูก
บน Windows ที่ไม่มี WebView2 และบน Phai Desktop; โปรแกรมเดิมที่ใช้ `browser` ทำงานเหมือนเดิม

ผมเริ่ม ว1 และ ว2 ได้ทันทีใน phai-studio ไม่ต้องรอใคร ว3 ต้องให้ session ของ phai-browser ทำ หรือเจ้านายอนุญาตให้ผมทำใน repo นั้น

---

## ข. phai-os ข้อ 1-6

| ข้อ | สถานะวันนี้ | ขั้นต่อไปที่เสนอ | เสร็จเมื่อ (ตามคำขอ) |
|---|---|---|---|
| **1 ธีมแก้วหยดน้ำดำเขียว** | ฟอร์ม Phai มีแล้ว (`Theme::PHAI`); ฟอร์ม Windows (phai-ui) และฟอร์มบนเว็บ (phai-web) ยังไม่มี | ธีม CSS ของ Studio ชื่อ `phai-glass` สำหรับฟอร์ม Windows และเว็บ (พื้นดำ แผ่นแก้ว ขอบบนวาว ปุ่มแคปซูลมีแสงเขียวข้างใน เมนูแคปซูลลอย) อ่านค่าจาก `phai-os/crates/phai-admin/src/look.rs` เป็นแบบ; phai-ui วาดแสงเรืองที่ CSS อธิบายไม่ได้ | เลือกธีมใน Studio แล้วฟอร์มเดียวกันบน Windows บนเว็บ และบน Phai OS หน้าตาเหมือนกัน (ภาพเทียบสามแบบ) |
| **2 ฉากหลังป่าไผ่** | ทำด้วยมือใน phai-admin (`glass.js` WebGL, `grove.rs` SVG นิ่ง) | ย้ายตัววาดเข้า Studio เป็น crate `phai-grove` (MIT): สองแบบ คือ CPU วาดภาพนิ่งหรือภาพเคลื่อนช้าลงพิกเซล (เครื่องไม่มีการ์ดจอ) และ shader สำหรับการ์ดจอ; ฟอร์มมี `background = "grove"` พร้อมสี ความเร็ว จำนวนชั้น | ฟอร์มใน Studio ใส่ฉากหลังนี้ได้ ปรับได้ วาดได้ทั้งเครื่องที่มีและไม่มีการ์ดจอ |
| **3 ไอคอนชุดของไผ่** | นำเข้าและตรวจ SVG ได้, เลือกไอคอนให้ปุ่มได้, cursor ได้แล้ว (6a27520) | ตัวแก้ไอคอนใน Studio: เปิด SVG เห็นภาพ 16 และ 24 จริง แก้ path แล้วตรวจด้วย phai-icon ทันที บอกบรรทัดที่ผิด (ใช้ editor ที่มีอยู่ + หน้าดูภาพข้างๆ) และไอคอนในเมนูของฟอร์ม | เลือกไอคอนให้ปุ่มและเมนูได้ วาดหรือแก้ไอคอนใน Studio โดยผ่านตัวตรวจของ phai-icon |
| **4 หน้าเว็บ HTML ธรรมดา** | phai-admin เขียน HTML เองด้วยมือ (`look.rs` ฯลฯ) | Studio เขียนฟอร์ม `platform = "phai"` เป็น HTML ฝั่งเซิร์ฟเวอร์ ไม่มี JavaScript (`phai_form::html`): ปุ่มเป็น `<button>` ใน `<form method=post>` ช่องพิมพ์ รายการ แท็บเป็นลิงก์ ฟอร์มเดียวกับที่วาดบนจอ; โปรแกรมรับ POST แล้วเรียกเมธอดเดียวกับ `clicked` | หน้าแอดมินอย่างน้อยหนึ่งหน้าของ phaid ออกแบบเป็น `.phf` แล้ว phaid ตอบเป็น HTML ที่ Studio เขียน เปิดบนมือถือเก่าได้ |
| **5 phai-ui บน Phai Desktop** | phai-app (phai-os) รันฟอร์ม Phai ได้แล้วทั้งบน Phai OS และ Windows | **ข้อเสนอเปลี่ยนแนว:** แทนที่จะ port phai-ui (Win32) ไปทั้งก้อน ให้ฟอร์ม Phai เป็นทางหลัก: (1) phai-surface มี control ที่ยังขาด (checkbox, radio, number, date, slider, tree, grid, chart, richtext) (2) Studio แปลงฟอร์ม Windows เป็นฟอร์ม Phai ได้ในคลิกเดียว | โปรแกรมที่สร้างด้วย Studio รันบน Phai Desktop โดยไม่แก้โค้ด (โปรแกรมเดิมผ่านตัวแปลง) |
| **6 เปลือกเดสก์ท็อป** | ขั้นแรกทำแล้ว (ฟอร์ม Phai, จัดการเซิร์ฟเวอร์); dock เป็นฟอร์มได้แล้ว (c23a824); แถบบนสุด (ไอคอน ด้านขวา นาฬิกาไทย) และแผงโปรแกรม `launcher` ทำแล้ว 2026-12-06 ค่ำ (ยกจาก phai-display) เหลือ phai-os วาดจากฟอร์ม | แถบเมนูบนสุด (`panel` class `menubar`: เมนูต้นไผ่ ชื่อโปรแกรม ภาษา นาฬิกาไทย) และเมนูต้นไผ่ที่ค้นหาไทยได้ (panel แบบ Start ของ Windows 11) ใน phai-surface แล้วให้ phai-os วาดจากฟอร์ม | แถบเมนู dock และเมนูเป็นฟอร์ม `.phf` และ phai-display วาดจากฟอร์มนั้น |

ลำดับที่เสนอใน ข.: **6 → 3 → 1 → 4 → 2 → 5** (6 กับ 3 ต่อจากที่ทำค้างไว้, 1 และ 4 ใช้ของจาก phai-admin, 2 ใหญ่กว่า,
5 ใหญ่ที่สุดและรอชั้นล่างของ phai-os)

---

## ความเสี่ยง (บอกครั้งเดียว เฉพาะที่มีผลต่อการตัดสินใจ)

- **Servo บน musl (ว7)** ยังไม่มีใครทำ ต้องใช้ VM แรงกว่า Alpine-Phai ที่มีอยู่ ตัวที่ทำให้ "บน Phai Desktop" ช้าคือข้อนี้ ไม่ใช่ Studio
- **ตัวแปลงเลขใน patch 0006** อยู่ในไฟล์ของ Servo (MPL 2.0) ว1 จึงเขียนใหม่จากสเปก ไม่ย้ายโค้ดนั้นมา เพื่อให้ `phai-counter` เป็น MIT ได้สะอาด

## ให้เจ้านายตัดสิน

1. **แยกโปรเซสแบบ WebView2** (ข้อเสนอข้างบน) หรือจะให้ใส่ Servo ลงในโปรแกรมเลย
2. **ชื่อ**: `phai-webview` (crate ข้อตกลง) และ **Phai Web Runtime** (ตัวที่ติดตั้งครั้งเดียว) ส่วน `phai-counter` เป็นตัวแปลงเลข
3. เมื่อเครื่องไม่มี Phai Web Runtime: **ใช้ WebView2 ไปก่อน** (ที่เสนอ: Windows ใช้ของเราก่อน ถ้าไม่มีค่อยใช้ Edge
   โปรแกรมเดิมจะได้ไม่เสีย) หรือเลิกใช้ WebView2 ทันที
4. ว3 **ให้ session ของ phai-browser ทำ** หรือให้ผมทำใน repo phai-browser
5. ข้อ 5: **ทางฟอร์ม Phai + ตัวแปลง** แทนการ port phai-ui ทั้งก้อน
