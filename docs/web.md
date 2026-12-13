# โปรแกรม Phai บนเว็บ และบนมือถือ (PWA)

ฟอร์ม `.phf` เดิม กับโค้ด Rust เดิมของโปรแกรม (`main_window.rs`) รันในเบราว์เซอร์ได้ ด้วยการคอมไพล์เป็น
WebAssembly แล้วติดตั้งลงมือถือ Android และ iPhone เป็นแอปได้ (PWA) ไม่ต้องผ่าน Play Store หรือ App Store
และไม่ต้องใช้ Mac

## ใช้อย่างไร

ใน Phai Studio: **Build > สร้างสำหรับเว็บ (PWA)** หรือ **Build > รันในเบราว์เซอร์** (สร้างแล้วเปิดในเบราว์เซอร์ของเครื่องนี้)

ได้โฟลเดอร์ `web/` ในโปรเจกต์:

| ไฟล์ | คืออะไร |
|---|---|
| `index.html` | หน้าเว็บ พร้อมธีม (`theme.css` ของโปรเจกต์ แปลงเป็น CSS ของเบราว์เซอร์) |
| `pkg/<ชื่อ>.js`, `pkg/<ชื่อ>_bg.wasm` | โปรแกรม (WebAssembly) |
| `manifest.webmanifest` | ชื่อ สี ไอคอน — ให้มือถือติดตั้งเป็นแอป |
| `sw.js` | service worker — เก็บไฟล์ไว้ ให้เปิดได้แม้ไม่มีเน็ต และรับเวอร์ชันใหม่เมื่อมีเน็ต |
| `icon-192.png`, `icon-512.png` | ไอคอนแอป (สี `--accent` ของธีม) |

**Build > Publish Web App...** สร้างแล้วส่ง `web/` ไปที่ปลายทางใน `Cargo.toml` `[package.metadata.phai-web] publish`:
โฟลเดอร์ (คัดลอก), `user@host:/path` (Windows `scp -r -o BatchMode=yes` ใช้ SSH key ไม่ถามรหัส) หรือ `github-pages`
(clone branch `gh-pages` ของ origin ลงโฟลเดอร์ชั่วคราว แทนไฟล์ด้วย `web/` + `.nojekyll` commit แล้ว push ไม่ force)

ติดตั้งลงมือถือ: อัปโหลดโฟลเดอร์ `web/` ขึ้นเว็บที่เป็น **HTTPS** (เว็บไซต์ของเราเอง, GitHub Pages ฯลฯ — service
worker ทำงานเฉพาะบน HTTPS หรือ localhost) แล้วเปิดในมือถือ:

- Android (Chrome): เมนู ⋮ > **ติดตั้งแอป** / **เพิ่มลงหน้าจอหลัก** หรือกดปุ่ม **ติดตั้ง** ในแถบ "ติดตั้งแอปนี้" ที่หน้าเว็บขึ้นเอง
- iPhone (Safari): ปุ่มแชร์ > **เพิ่มลงหน้าจอโฮม** (หน้าเว็บขึ้นแถบบอกวิธีนี้พร้อมภาพปุ่มแชร์)

ภาษา: ไทยเมื่อเครื่องตั้งภาษาไทย หรือบังคับด้วย `?lang=th` / `?lang=en` ต่อท้ายที่อยู่

## มือถือไปทาง PWA เป็นทางหลัก (เจ้านาย 2026-12-10)

เจ้านาย: **"ไม่ต้องผ่าน App Store หรือ Google Play <<<< ทิ้งพวกมันไว้ข้างหลัง"**, **"ฉันมั่นใจว่า pwa จะเป้นเทคโนโลยีต่อไป
ถัดจาก app"**, **"phai studio เองต้องพร้อม รับ กับจุดนี้ ต้องมี การวาดบน desktop หลายๆ size เหมือนๆ กับ มือถือ ไอแพด แทบเล็ต
และรองรับ rust"** (คำขอจาก phai-saphan ใน docs/requests.md) โค้ดของโปรแกรมยังเป็น Rust ตัวเดียวทุกที่

### ปุ่ม "ติดตั้งแอปนี้" (`crates/phai-web/src/install.rs`)

PWA ที่ Studio สร้างเสนอให้ติดตั้งตัวเอง เป็นภาษาไทย ตามวิธีของแต่ละเครื่อง:

| ที่ไหน | ขึ้นอะไร |
|---|---|
| Chrome, Edge, Samsung Internet, Android | แถบล่าง: ไอคอนแอป "ติดตั้งแอปนี้" "เปิดจากหน้าจอโฮมได้ ใช้ได้แม้ไม่มีเน็ต" ปุ่ม **ติดตั้ง** (เปิดคำถามติดตั้งของเบราว์เซอร์เอง) และ **ไม่ใช่ตอนนี้** ขึ้นเมื่อเบราว์เซอร์บอกว่าติดตั้งได้ (`beforeinstallprompt`; เบราว์เซอร์อาจบอกช้า หลังคนใช้หน้าไปสักพัก) |
| iPhone, iPad (ทุกเบราว์เซอร์ ไม่มีเหตุการณ์นี้) | แถบเดียวกัน บอกวิธี: ภาพปุ่มแชร์ "1. แตะปุ่มแชร์" ภาพปุ่มบวก "2. เพิ่มลงหน้าจอโฮม" ปุ่ม **ไม่ใช่ตอนนี้**; iPad ที่บอกว่าเป็น Mac แต่มีจอสัมผัสก็นับเป็น iPad |
| ติดตั้งแล้ว (เปิดแบบ standalone/fullscreen/minimal-ui หรือ `navigator.standalone`), อยู่ใน frame ของหน้าอื่น, กด **ไม่ใช่ตอนนี้** ไปแล้ว (จำใน localStorage `phai-install`; หรือกด ติดตั้ง แล้วปิดคำถามของเบราว์เซอร์), เบราว์เซอร์ที่ไม่มีทั้งสองทาง (Firefox บนคอมพิวเตอร์) | ไม่ขึ้นอะไรเลย ไม่ถามซ้ำ |

- หน้าตามาจากธีมของโปรเจกต์: แถบเป็น `panel` class `card` คำหัวเป็น `label` class `heading` ปุ่มเป็น `button` class `primary` และ
  `quiet` ชื่อตามมาตรฐานธีม (phai-theme `standard.rs`) ธีมไหนก็วาดได้; CSS ของหน้า (`.phai-install` ใน `BASE_CSS`) แค่วางไว้ล่างจอ
  ไม่ทับขอบจอมือถือ (`safe-area-inset-bottom`) ลดภาพเคลื่อนไหวเมื่อคนตั้งไว้
- หน้าเว็บจับเหตุการณ์ของเบราว์เซอร์ตั้งแต่บรรทัดแรก (`INSTALL_JS` ใน `index_html`) เพราะมันมาก่อนโปรแกรม (WebAssembly) จะเริ่มได้
- ปิดได้ทั้งโปรเจกต์: `[package.metadata.phai-web] install = "off"` (หน้าเว็บมี `<meta name="phai-install" content="off">`
  และเบราว์เซอร์ใช้วิธีของมันเองตามเดิม)
- โปรแกรมทำปุ่มของตัวเองได้ (เมนู "ติดตั้งแอปนี้"): `phai_ui::device::install()` เปิดคำถามของเบราว์เซอร์ หรือบน iPhone/iPad
  ขึ้นแถบบอกวิธี (แม้เคยกดไม่ใช่ตอนนี้ เพราะคนขอเอง) และ `device::now().installable` บอกว่าทำได้ตอนนี้ไหม
  บน Windows และ Phai OS เป็น `false` และ `install()` ไม่ทำอะไร (โปรแกรมติดตั้งอยู่แล้ว) โค้ดเดียวกันใช้ได้ทุกที่

### "ข้อมูลเครื่อง" ชุดเดียวทุกที่ (`phai_ui::device`)

`device::now()` คืน `Device` ชื่อเดียวกันบน Windows (`crates/phai-ui/src/device.rs`), Phai OS (`crates/phai-ui-os/src/device.rs`)
และเว็บ/PWA (`crates/phai-web/src/device.rs`) ตัวค่าและคำไทยอยู่ไฟล์เดียว `crates/phai-ui/src/device_info.rs`
`device::on_change(|d, what| ...)` บอกเมื่อเปลี่ยน (`What::Online`, `Battery`, `Screen`, `Theme`, `Visible`...), `device::rows(&d)`
ได้ทุกค่าเป็นคำที่คนอ่าน ค่าที่ที่นั้นอ่านไม่ได้เป็น `None` แสดง "ไม่ทราบ" ไม่เดา ไม่มีอะไรที่ระบุตัวคนหรือเครื่อง (ไม่มีเลขเครื่อง บัญชี
ชื่อ ที่อยู่ ตำแหน่ง กล้อง ไมค์ การแจ้งเตือน: สิ่งเหล่านี้ต้องถามคนก่อน และไม่อยู่ในชุดนี้)

| ค่า | Windows | Phai OS | เว็บ / PWA |
|---|---|---|---|
| วันเวลา, เขตเวลา | GetDynamicTimeZoneInformation (ชื่อแบบ Windows: SE Asia Standard Time) | /etc/localtime (ชื่อ IANA, offset จากข้อมูล TZif) | Intl (ชื่อ IANA: Asia/Bangkok) |
| ภาษา (ลำดับ) | GetUserPreferredUILanguages | LANGUAGE, LC_ALL, LC_MESSAGES, LANG | navigator.languages |
| ปฏิทิน, ตัวเลข | GetLocaleInfoEx (CAL_THAI = พ.ศ.; เลขไทยเมื่อตั้งให้แทนตัวเลข) | ไม่ทราบ (Phai OS ยังไม่มี locale ของเรื่องนี้) | Intl resolvedOptions (calendar, numberingSystem) |
| ต่อเน็ตอยู่ไหม, ชนิดเน็ต | GetNetworkConnectivityHint (Windows 10 2004 ขึ้นไป), GetAdaptersAddresses (Wi-Fi/สาย/มือถือ) | default route ใน /proc/net, /sys/class/net | navigator.onLine; ชนิด: `connection.type` (Chrome บน Android เท่านั้น ที่อื่นไม่ทราบ) |
| แบต | GetSystemPowerStatus (ไม่มีแบต = "ไม่มีแบตเตอรี่") | /sys/class/power_supply | getBattery() (Chrome, Edge; Safari/Firefox ไม่ทราบ) |
| จอ (ขนาด แนว ความละเอียด), สัมผัส | GetSystemMetrics, GetDpiForSystem, SM_MAXIMUMTOUCHES | ไม่ทราบ (รอ phai-app ส่งให้) | screen, devicePixelRatio, maxTouchPoints |
| ธีมมืด, ลดภาพเคลื่อนไหว | AppsUseLightTheme, SPI_GETCLIENTAREAANIMATION | ไม่ทราบ (รอ phai-app) | prefers-color-scheme, prefers-reduced-motion |
| แกน CPU, RAM | available_parallelism, GlobalMemoryStatusEx | available_parallelism, /proc/meminfo | hardwareConcurrency, deviceMemory (Chrome เป็นขั้น ไม่เกิน 8) |
| พื้นที่เก็บ | ไดรฟ์ที่โปรแกรมอยู่ (GetDiskFreeSpaceExW) | statvfs ของโฟลเดอร์โปรแกรม | storage.estimate() (ที่หน้านี้ใช้ และที่ยังใช้ได้) |
| ถูกดูอยู่ไหม | หน้าต่างของโปรแกรมแสดงอยู่และไม่ถูกย่อ | ไม่ทราบ | document.visibilityState |
| ติดตั้งเป็นแอป / ติดตั้งได้ตอนนี้ | ใช่ / ไม่ | ใช่ / ไม่ | display-mode / beforeinstallprompt หรือ iPhone-iPad |

event: เว็บใช้เหตุการณ์ของเบราว์เซอร์เอง (online, offline, resize, orientationchange, languagechange, visibilitychange,
appinstalled, media query change, battery, connection) และอ่านใหม่ทุกนาทีสำหรับสิ่งที่ไม่มีเหตุการณ์ (เขตเวลา พื้นที่เก็บ); Windows อ่านใหม่ทุก
2 วินาที (thread timer ของ message loop); Phai OS ทุก 2 วินาทีบน timer ของฟอร์ม นาฬิกาเดินเองไม่นับเป็นการเปลี่ยน พื้นที่เก็บนับเมื่อขยับ 1 MB ขึ้นไป

### ออกแบบทุกขนาดจอบนเดสก์ท็อป: View > Device Preview (Shift+F4)

จอที่มี (ขนาดออกแบบ = CSS px บนเว็บ = points บน iPhone/iPad = dp บน Android; ตั้งตรง):

| จอ | ขนาด | มาจาก |
|---|---|---|
| มือถือ | 390 × 844 | เดิม |
| มือถือจอเล็ก | 360 × 640 | เดิม |
| แท็บเล็ต | 820 × 1180 | เดิม |
| เดสก์ท็อป | 1280 × 800 | เดิม |
| มือถือจอใหญ่ | 440 × 956 | apple.com/iphone/compare: "2868-by-1320-pixel resolution at 460 ppi" ÷ 3 |
| iPad mini | 756 × 1158 | apple.com/ipad-mini/specs: "2316-by-1512 resolution at 326 ppi" ÷ 2 (ร่างในคำขอ 744 × 1133 คือรุ่นก่อน) |
| iPad Pro 11 นิ้ว | 834 × 1210 | apple.com/ipad-pro/specs: "2420-by-1668-pixel" ÷ 2 |
| iPad Pro 13 นิ้ว | 1032 × 1376 | apple.com/ipad-pro/specs: "2752-by-2064-pixel" ÷ 2 (ร่างในคำขอ 1024 × 1366 คือ 12.9 นิ้วรุ่นก่อน) |
| แท็บเล็ต Android | 800 × 1280 | ร่างในคำขอ (แท็บเล็ต 10 นิ้วทั่วไป) **ยังไม่ได้ตรวจกับเอกสารของผู้ผลิต** |

อ่านจากหน้าผู้ผลิตเมื่อ 2026-12-10 หน้าของ Apple ให้แค่พิกเซล ตัวหาร (×3 iPhone, ×2 iPad) ยังเป็นความรู้ ไม่ได้มาจากเอกสาร
(หน้า Layout ของ Apple HIG ไม่มีตารางขนาดจอแล้ว) จึงต้องเปิดหน้าทดสอบบนเครื่องจริง แถว "จอ" บอกขนาดที่เครื่องนั้นเห็นจริง
- ป้ายใต้จอบอกชั้นขนาดของ Android (developer.android.com, window size classes ที่อ่านแล้ว): จอแคบ < 600, จอกลาง 600-839,
  จอกว้าง 840-1199, จอใหญ่ 1200-1599, จอใหญ่มาก ≥ 1600
- **เพิ่มจอ...**: ชื่อและขนาด เช่น `ตู้คีออสก์ 1080x1920` จำใน Cargo.toml ของโปรเจกต์ `[package.metadata.phai] screens =
  "ตู้คีออสก์ 1080x1920; เครื่องสแกน 480x800"` (120 ถึง 8192, ชื่อไม่ซ้ำ, ไม่เกิน 24 จอ) **เอาออก** ลบจอของโปรเจกต์ที่เลือกอยู่

ฟอร์มเดียวจัดตัวเองได้ทุกขนาด: anchor, dock, flow ขยายตามจอ และบนจอแคบกว่าฟอร์ม `PhoneLayout = stack` (ค่าเริ่มต้น) เรียงลงมาทีละตัว
**PhoneOrder** (ใหม่, property ของ control): `read` ตามลำดับการอ่าน, `first` ขึ้นก่อนตัวอื่น, `last` ไปท้ายสุด เช่นแผงข้างทางซ้ายบนจอกว้าง
ลงไปอยู่ใต้หน้าบนมือถือ control ที่อยู่ใน panel, group หรือกรอบ ไปกับค่าของมัน (ตัวในสุดที่ตั้งไว้) เป็นฟอร์มชุดเดียว ไม่ใช่ฟอร์มแยกต่อขนาด
Device Preview และหน้าเว็บเรียงด้วยตัวเลขชุดเดียวกัน (phai-form `stack_key`, phai-web `stack_order`)

### หน้าทดสอบ: `examples/devicepage` (ข้อมูลเครื่อง · Device info)

ฟอร์มเดียว (`main_window.phf`): ตารางทุกค่าของ `device::now()`, ปุ่ม อ่านใหม่, ปุ่ม ติดตั้งแอปนี้ (เปิดเมื่อ `installable`), กล่อง
"สิ่งที่เปลี่ยน" บันทึกทุก `on_change` โปรแกรมเดียวกันรันบน Windows และเว็บ
```
phai-studio web examples/devicepage
```
(`phai-studio web FOLDER` คำสั่งใหม่: Build for Web แบบไม่เปิดหน้าต่าง) แล้วเปิด `examples/devicepage/web` ผ่าน HTTPS หรือ localhost

ผลจริงที่จดไว้ (2026-12-10, เครื่องพัฒนา Windows 11, 22 แกน, RAM 32 GB, แบต):
- **Windows (phai-ui)**: ทราบครบ 19 จาก 19 ค่า: เขตเวลา SE Asia Standard Time (UTC+7:00), ภาษา en-US, ค.ศ., เลขอารบิก, ต่อเน็ต
  ผ่าน Wi-Fi, แบต 80% ไม่ได้ชาร์จ (Windows ตั้งชาร์จถึง 80%), จอ 1440 × 900, ไม่มีจอสัมผัส, สว่าง, 22 แกน, 31.7 GB
- **เบราว์เซอร์ในแอป Claude (Chromium 156 บน Windows)**: ทราบ 18 จาก 19 (ชนิดเน็ต "ไม่ทราบ" ตามที่คาด) เขตเวลา Asia/Bangkok
  (UTC+7:00), ภาษา en-US, th, แบต 80% "กำลังชาร์จ" (เบราว์เซอร์นับเสียบปลั๊กว่าชาร์จ ต่างจาก Windows), จอ 1440 × 900 ×2,
  RAM 32 GB (deviceMemory), พื้นที่เก็บ 0 MB / 4.8 GB; event ที่เห็น: battery, storage (มาทีหลัง), screen (เปลี่ยนเป็น 390 × 844
  แล้วฟอร์มเรียงลง), theme (สลับเป็นมืด), installed (เหตุการณ์ติดตั้งมา ปุ่มของฟอร์มเปิด)
- **แถบติดตั้ง**: ส่ง `beforeinstallprompt` แบบที่ Chrome ส่ง: แถบขึ้นตามธีม กด ติดตั้ง แล้วปิดคำถาม: แถบหาย จำ "no" โหลดใหม่แล้ว
  ไม่ขึ้นอีก; หน้าที่บอกว่าเป็น iPad (ทดสอบด้วยสำเนาหน้าที่ตั้ง userAgent ไว้นอก repo): แถบบอกวิธีพร้อมภาพปุ่มแชร์ ขึ้นเอง และปุ่ม
  ติดตั้งแอปนี้ ของฟอร์มเปิดแถบนี้อีกครั้งหลังกดไม่ใช่ตอนนี้
- **ยังไม่ได้ทดสอบ (รอเครื่องจริง)**: iPhone, iPad, แท็บเล็ต Android, มือถือ Android จริง; Chrome/Edge จริงบน Windows ที่ติดตั้ง
  ได้จริง (เบราว์เซอร์ในแอปไม่ยอมลง service worker จึงไม่ส่งเหตุการณ์ติดตั้งเอง); Phai OS บน VM (เทสต์ของตัวอ่าน Linux ผ่านบน
  Windows ด้วยข้อมูลที่สร้างเอง และ `cargo check --target x86_64-unknown-linux-musl` ผ่าน ยังไม่ได้รันบน Alpine)
  ตาราง "ค่าไหนอ่านได้ที่ไหน" ข้างบนช่องเว็บบน iPhone/Android ยังมาจากเอกสารของเบราว์เซอร์ ไม่ได้ตรวจบนเครื่อง

### งานถัดไป เรียงตามลำดับ (2026-12-10)

1. **ทดสอบบนเครื่องจริง**: `phai-studio web examples/devicepage` แล้ววาง `web/` บน HTTPS (service worker และการติดตั้งต้องเป็น HTTPS;
   Run on Phone ผ่าน LAN เป็น http จึงติดตั้งไม่ได้) เปิดบน iPhone, iPad, Android, Chrome/Edge บน Windows จดค่าลงตารางข้างบนแทนค่าจากเอกสาร
   ยืนยันขนาดจอและตัวคูณ ×2/×3 ของ Apple, ปุ่มติดตั้งเปิดคำถามจริง, หลังติดตั้งแถบไม่ขึ้นอีก
2. **Phai OS บน VM Alpine-Phai**: devicepage สำหรับ Linux (phai-ui-os) แล้วจดค่า
3. **phai-app ส่งขนาดจอ สัมผัส ธีมมืด ลดภาพเคลื่อนไหว และการถูกดูให้โปรแกรม** ให้ค่า "ไม่ทราบ" บน Phai OS เหลือน้อยที่สุด
4. **ช่อง install ในหน้าต่าง Web App (PWA)...** ของ Studio (ตอนนี้ต้องแก้ Cargo.toml เอง)
5. **Device Preview แสดงแถบติดตั้งและ safe area ของ iPhone** (รอยบาก แถบล่าง) ทับจอ ให้ผู้ออกแบบเห็นว่าบังอะไร
6. **ขนาดแท็บเล็ต Android** ตรวจกับเอกสารผู้ผลิตหรือวัดด้วยหน้าทดสอบ
7. Windows: ชื่อเขตเวลาแบบ IANA ถ้าโปรแกรมต้องเทียบกับเว็บ

## เว็บไซต์ไผ่: เว็บของภาษาไผ่ · PHS (2026-12-13, phai-phs ร1.6)

โปรแกรมบนเว็บข้างบนรันในเบราว์เซอร์ (WebAssembly) เว็บไซต์ไผ่รันบนเซิร์ฟเวอร์: หน้าละไฟล์ `.phs` (HTML กับ `<?= ?>` `<?phs ?>`)
ที่ `phs` แปลงเป็น Rust (phai-phs docs/phs.md)
- **File > New Project > เว็บ > เว็บไซต์ไผ่ (ภาษาไผ่)**: Studio ให้ `phs new` สร้าง (Cargo.toml ที่ชี้ crate ของ phs, `.phj`,
  `pages/index.phs` `index.rs`, `layouts/main.phs`, `public/site.css`) แล้วเปิด `pages/index.phs` ในตัวแก้ (สีของแท็กภาษาไผ่)
- **เริ่ม (F5 หรือ Ctrl+F5)** ของโปรเจกต์ที่ Cargo.toml มี `[package.metadata.phs]`: `phs dev` ที่ 127.0.0.1 พอร์ตที่ว่าง บรรทัดของ phs
  ขึ้นใน Output เปิดเบราว์เซอร์เมื่อเว็บตอบ บันทึกไฟล์เมื่อไร phs build ใหม่เอง **หยุด** ปิดทั้ง phs และเว็บที่มันรัน
- **เปิดในหน้าต่างของ Studio เอง** (2026-12-13, phs_blueprint พ1): เว็บขึ้นในหน้าต่างที่ Phai Web Runtime วาด (`phai-webapp.exe` ข้าง Studio)
  ไม่ใช่เบราว์เซอร์ของเครื่อง หน้าเว็บของ `phs dev` โหลดตัวเองใหม่เมื่อ build ใหม่ **หยุด** ปิดหน้าต่างนั้นด้วย; ไม่มี Runtime หรือ phai-webapp
  หรือ Options `web_in_browser = 1`: เปิดเบราว์เซอร์ของเครื่องแทน
- **ผิดตรงไหน ขึ้นใน Error List:** ทั้งความผิดของหน้า (`pages/x.phs:3:9: ...`) และของ Rust ที่ phs ชี้กลับมาที่บรรทัดใน `.phs`
  ดับเบิลคลิกแล้วไปบรรทัดนั้น build ผ่านแล้วรายการว่าง
- **โปรเจกต์ Rust บนเว็บ** (`language = "rust-web"` ใน `.phj`, เช่น แอปมือถือ PWA): F5 สร้างสำหรับเว็บแล้วเปิดในหน้าต่างเดียวกันนี้ (Run as App)
- หา `phs` จาก: ตัวแปร `PHS` (ที่อยู่ของ phs.exe), PATH, ข้าง phai-studio.exe ไม่มีก็บอกวิธีติดตั้ง ไม่ทำอะไรต่อ
- โค้ด: `apps/studio/src/phs.rs`; เทสต์จริง `PHS=...\phs.exe cargo test -p phai-studio phs::tests -- --ignored` (สร้างเว็บ, build, ขอหน้าแรก, หยุด;
  38 วินาทีบนเครื่องของเจ้านาย 2026-12-13)
- ยังไม่มี: ไฟล์คำแปลของฟอร์มเป็น `.pht` (phai-phs ร-ข), Publish เว็บไซต์ไผ่ (`phs build --release`/`phs pack`) จากเมนูของ Studio

## ทำงานอย่างไร

- `phai-web` (crate ใหม่) มีชนิดและเมธอดชื่อเดียวกับ `phai_ui::ctl` (`TextBox::text()`, `ComboBox::selected_item()`,
  `ListView::items_add()`, `StatusBar::set_part_text()`, `Timer`...) และ `phai_ui::text::{t, tf}` เดียวกัน
- Studio เขียน `src/web/<ฟอร์ม>_ui.rs` จากฟอร์ม: `<Form>Ui` และ `<Form>Events` เหมือนเวอร์ชัน Windows ทุกเมธอด
- Cargo.toml ของโปรเจกต์: phai-ui และ windows ย้ายไปอยู่ใต้ `[target.'cfg(not(target_arch = "wasm32"))'.dependencies]`
  และเพิ่ม phai-web ใต้ `[target.'cfg(target_arch = "wasm32")'.dependencies]`
- main.rs: `#[cfg(target_arch = "wasm32")] extern crate phai_web as phai_ui;` และ `mod xxx_ui;` บนเว็บใช้ไฟล์ใน `src/web/`
  — โค้ดของโปรแกรมเองไม่ต้องแก้ ไฟล์เดียวใช้ทั้งสองที่
- ตำแหน่ง control: anchor และ dock เป็น CSS (`left/right/top/bottom`) — ขยายตามจอ; จอแคบกว่าที่ออกแบบ (มือถือ) ย่อทั้งฟอร์มให้พอดีความกว้าง
- ฟอร์มที่สอง (`show`) เปิดเป็นกล่องทับหน้า มีปุ่มปิด; `show_dialog` บนเว็บไม่รอ (คืน `None` ทันที)

## หน้าเว็บที่ Studio เขียน: บทเรียนจากเบราว์เซอร์ไผ่ (2026-12-10)

เบราว์เซอร์ไผ่เขียนหน้าของตัวเอง (แท็บใหม่, เกี่ยวกับ, ตั้งค่า) เป็น HTML แบบเดียวกับที่ Studio เขียน วันนี้เจ้านายเห็นปัญหาสี่อย่าง
แก้ได้ทั้งหมด และแต่ละข้อเป็นกฎสำหรับทุกหน้าที่ Studio เขียน (`phai-form/src/web.rs` ทำถูกอยู่แล้วทั้งสี่ข้อ ข้อนี้มีไว้ให้คงไว้):

1. **ชื่อ class ต้องเป็นของ Studio เอง ขึ้นต้นด้วย `phai-`** ห้ามใช้ชื่อสั้นอย่าง `.m` `.s` `.h`
   - เกิดอะไรขึ้น: กฎ `.m{padding:3px 12px;border-bottom:1px solid}` ของหน้า console ไปโดนเข็มนาทีของนาฬิกา ซึ่งมี class `m` เหมือนกัน
   - ผล: เข็มถูกบีบเหลือติ่ง และขอบล่างกลายเป็นเส้นขาว ที่ 100% แทบไม่เห็น พอซูม 250% เห็นชัด
   - หาเจอได้อย่างไร: ตัดกฎ 165 กฎออกทีละส่วน แล้วทีละกฎ
   - ตอนนี้: เบราว์เซอร์ไผ่มี test ที่ล้มทันทีถ้ากฎใดเอื้อมมาถึงนาฬิกาจากข้างนอก
   - กฎ: CSS ของ Studio ใช้ `.phai-<kind>` (บรรทัด 791-792) ทุกตัว และ CSS ของธีมก็ต้องใช้ชื่อชุดเดียวกัน ("อิสระบนมาตรฐานเดียว")
2. **script ที่หน้าต้องใช้ ห้ามเป็นไฟล์แยกที่ทำให้หน้าหยุดอ่าน** ถ้าเป็นไฟล์ต้องเป็น `type="module"` หรือ `defer` ถ้าเล็กให้ใส่ไว้ในหน้าเลย
   - เกิดอะไรขึ้น: `<script src="icons/phai-clock.js">` ทำให้หน้าหยุดรอ และไฟล์นี้มาหลังรูปทุกรูปในหน้า
   - วัดได้: ก่อนแก้หน้าพร้อมที่ 1,400 ms หลังใส่ script ไว้ในหน้าเหลือ 62-166 ms
   - ตอนนี้: Studio ใช้ `type="module"` ซึ่งไม่ทำให้หน้าหยุดอ่าน ถูกต้องแล้ว
3. **รูป SVG ห้ามยืด** (`preserveAspectRatio="none"`)
   - กฎ: ให้แต่ละรูปมีสัดส่วนของตัวเอง มี viewBox พอดีกับสิ่งที่วาด และวางด้วย CSS เป็นร้อยละของกรอบ จะคมทุกระดับซูม
   - ตัวอย่าง: เข็มนาฬิกาแต่ละอันของเบราว์เซอร์ไผ่ (places.rs `clock_parts`) และ test ตรวจว่าตำแหน่งใน CSS ตรงกับโลโก้
4. **เปลี่ยนธีมหรือภาษาแล้ว หน้าที่เปิดอยู่ต้องเปลี่ยนตามทันที**
   - เกิดอะไรขึ้น: สีของธีมถูกใส่ลงในหน้าตอนเขียน หน้าที่เปิดค้างไว้จึงยังเป็นสีเดิม
   - ตอนนี้ในเบราว์เซอร์ไผ่: เปลี่ยนธีมหรือภาษาแล้วเขียนหน้าที่เปิดอยู่ใหม่ทุกแท็บและโหลดใหม่ (`own_pages_anew`) เจ้านายลองแล้วว่า "ว๊าวมาก"
   - สำหรับเว็บของ Studio: ให้ธีมเป็นตัวแปร CSS (`--accent`...) แล้วเปลี่ยนค่าตัวแปร หน้าเปลี่ยนตามได้โดยไม่ต้องโหลดใหม่
   - งานต่อ: เมื่อ Studio มีปุ่มเปลี่ยนธีมบนเว็บ ให้ทำแบบนี้

## มีบนเว็บ / ยังไม่มี

มี: เมนูบาร์ (เมนูย่อยซ้อน, ติ๊ก, check_on_click, รายการสีเทา, ไอคอน, ปุ่มลัด Ctrl+...), toolbar (ปุ่มกดค้างติ๊กพร้อมเมนู;
บนมือถือเป็นข้อความเพราะไม่มีฟอนต์ไอคอนของ Windows), `ui.item_checked`, `set_item_checked`, `set_item_enabled`,
label, edit (รวม password, placeholder), textarea, richtext (เป็นข้อความธรรมดา), button, checkbox, radio, combo,
listbox, checkedlist, list (ListView), grid (แก้ในช่องได้), number, date, calendar, slider, progress, group, panel,
tabs, link, picture, statusbar, timer; event `on_click` `on_change` `on_select`, Click DoubleClick Enter Leave KeyDown
KeyUp KeyPress MouseDown MouseUp MouseMove MouseEnter MouseLeave CheckedChanged TextChanged, Shown, `loaded`

มีด้วย (2026-11-21): เมนูคลิกขวา (`phai_ui::menu::context_menu`, บนมือถือกดค้าง 550ms, Opening ก่อนเปิด) และ
tree (`phai_ui::tree`, `TreeView` เมธอดเดียวกับ Windows, `Node`, ลูกศรเปิดปิด คีย์บอร์ด, `change` = AfterSelect)

มีด้วย (2026-11-22): **Paint** ของ panel / picture (`phai_ui::paint::PaintEventArgs` ชุดเดียวกับ Windows: clear, fill_rect,
draw_line, draw_text, draw_text_centered, draw_pixels, draw_pixels_alpha, fit — วาดลง `<canvas>` ที่เต็ม control คมตาม
ความละเอียดจอมือถือ วาดใหม่เมื่อหน้าเปลี่ยนขนาดและเมื่อ `ui.x.invalidate()`), **MouseWheel** (`e.delta` 120 ต่อหนึ่งจังหวะ
เหมือน Windows, หน้าไม่เลื่อนตาม), `client_size()`; panel / picture ที่มี KeyDown/KeyPress รับโฟกัสได้ (`tabindex`)

**ตารางที่ผูกฐานข้อมูล (`bind`) บนเว็บ (2026-11-21):** เบราว์เซอร์ต่อฐานข้อมูลตรงไม่ได้ จึงมี **เซิร์ฟเวอร์ข้อมูล**
- สร้างสำหรับเว็บแล้ว Studio เขียนโฟลเดอร์ `data-server/` (package แยก ใช้ phai-data อย่างเดียว + `src/data_sources.rs`
  ของโปรเจกต์) ให้บริการเฉพาะตารางและคอลัมน์ที่ฟอร์มผูก ชื่อ `ฟอร์ม/grid` เช่น `main_window/customers` ไม่รับ SQL
- `POST .../phai-data/load` `{"table"}` และ `.../save` `{"table","loaded","rows":[[tag,[...]]]}` (`phai_data::server`)
- รัน: `cd data-server` แล้ว `cargo run --release` พร้อม `PHAI_DB_PASSWORD`, `PHAI_DATA_TOKEN` (รหัสเข้าใช้ ต้องมีเสมอ
  ไม่ตั้ง = สุ่มให้แล้วพิมพ์ออกมา เพราะ "เฉพาะเครื่องนี้" กันไม่ได้: เว็บอื่นที่เปิดในเบราว์เซอร์ก็ถาม 127.0.0.1 ได้ และ nginx ส่งต่อมา
  ก็มาจากเครื่องนี้หมด; ใส่รหัสผิดรอ 1 วินาทีทีละครั้ง เดารหัสเร็ว ๆ ไม่ได้), `PHAI_DATA_ADDR` (ค่าเริ่มต้น `127.0.0.1:8791`) วางหลัง HTTPS ของเว็บที่ `/phai-data/` เช่น nginx
  `location /phai-data/ { proxy_pass http://127.0.0.1:8791; }` หรือคนละที่: `[package.metadata.phai-web] data-url = "https://..."`
- หน้าเว็บ (`phai_web::data`): `reload_x` / `save_x` เหมือน Windows แต่เริ่มงานแล้วคืนทันที (save คืน `Ok(0)`) ตารางเติมเมื่อ
  คำตอบมา ผิดพลาดขึ้นข้อความ; รหัสเข้าใช้ถามครั้งแรกแล้วเก็บใน localStorage; ดับเบิลคลิกใต้แถวสุดท้ายเพิ่มแถว Ctrl+Delete ลบแถว
- Run in Browser / Run on Phone: Studio build และเปิดเซิร์ฟเวอร์ข้อมูลเอง (job object ปิดตามเมื่อปิด Studio) ส่งต่อ `/phai-data/`
  จากเซิร์ฟเวอร์หน้าเว็บ; รหัสเข้าใช้ 6 หลักสุ่มครั้งเดียวต่อการเปิด Studio (`web::session_key`): หน้าของเครื่องนี้
  (`localhost`/`127.0.0.1` และ Origin เดียวกัน) ได้รหัสจากเซิร์ฟเวอร์หน้าเว็บโดยไม่ต้องถาม; มือถือพิมพ์เอง (แสดงในแถบสถานะ)
- phai-data build บน Linux ได้แล้ว (`windows` เฉพาะ Windows; native-tls ต้องมี OpenSSL)

ยังไม่มี (Studio บอกชื่อ control ที่ไม่ขึ้นบนเว็บหลังสร้าง): split container,
user control, dialog แบบ component (Open/Save/Folder/Color/Font), ErrorProvider, NotifyIcon, การพิมพ์, BindingSource
— โค้ดที่เรียกสิ่งเหล่านี้จะ build สำหรับเว็บไม่ผ่าน

## เครื่องมือที่ต้องมี (ฟรี ติดตั้งครั้งเดียว)

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
```
