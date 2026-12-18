# phai-webview: ข้อตกลงระหว่างโปรแกรมกับ Phai Web Runtime

แผน ว2 (docs/plan-big-requests.md) crate `crates/phai-webview` (Phai License 1.1, ไม่มี dependency) เจ้านาย 2026-12-06: "ทำหมดทุก ว เลย"

โปรแกรมที่ทำด้วย Studio ไม่ link เครื่องยนต์เว็บ แต่เปิด **Phai Web Runtime** (`phai-web-runtime`, Servo กับ patch ของไผ่
ทำใน phai-browser ติดตั้งครั้งเดียวต่อเครื่อง) เป็นโปรเซสลูก แล้วคุยผ่าน stdin (คำสั่ง) กับ stdout (เหตุการณ์) ของมัน

## หา runtime (`phai_webview::runtime()`)

ตามลำดับ: ตัวแปร `PHAI_WEB_RUNTIME` (path ของโปรแกรม) → ข้างโปรแกรม `phai-web-runtime.exe` หรือ `phai-web-runtime\phai-web-runtime.exe`
→ ที่ตัวติดตั้งวาง `%ProgramFiles%\Phai\WebRuntime\` แล้ว `%LOCALAPPDATA%\Phai\WebRuntime\` (Linux: `/usr/lib/phai/web-runtime/`,
`~/.local/lib/phai/web-runtime/`)

## รูปข้อความ

ทุกข้อความ: ความยาว (4 ไบต์ little-endian นับ tag กับข้อมูล) · tag (1 ไบต์) · ฟิลด์เรียงกัน
ตัวเลข little-endian (`u8` `u32` `i32` `f32`) · คำ = ความยาว UTF-8 (`u32`) ตามด้วยไบต์ · ไบต์ = ความยาว (`u32`) ตามด้วยไบต์
ข้อความยาวเกิน 128 MB ถือว่าสายเสีย

### คำสั่ง (โปรแกรม → runtime)

| tag | คำสั่ง | ฟิลด์ |
|---|---|---|
| 1 | Open | url: คำ |
| 2 | Resize | width u32, height u32, scale f32 (พิกเซลต่อ CSS px) |
| 3 | Mouse | kind u8 (0 move, 1 down, 2 up, 3 leave), x i32, y i32, button u8 (0 ซ้าย 1 กลาง 2 ขวา 3 back 4 forward) พิกเซลของภาพ |
| 4 | Wheel | x i32, y i32, dx f32, dy f32 (บรรทัด ลงเป็นบวก) |
| 5 | Key | down u8, key: คำ (ชื่อแบบ `KeyboardEvent.key` ของ DOM), mods u8 (1 ctrl, 2 shift, 4 alt, 8 meta) |
| 6 | Text | คำที่พิมพ์ (ตัวไทย, สิ่งที่ IME ทำ) |
| 7-10 | Back, Forward, Reload, Stop | - |
| 11 | Eval | id u32, script: คำ → เหตุการณ์ EvalDone |
| 12 | Post | คำ → event `message` ของ `window.chrome.webview` ในหน้า (แบบ WebView2 หน้าเดิมใช้ได้) |
| 13 | Focus | u8 |
| 14 | Answer | id u32, ok u8, text: คำ (คำตอบของ Dialog) |
| 15 | TrustHost | host: คำ (ยอมใบรับรองที่ไม่น่าเชื่อถือของ host นี้) |
| 16 | Quit | - (stdin ปิด = Quit เหมือนกัน) |

### เหตุการณ์ (runtime → โปรแกรม)

| tag | เหตุการณ์ | ฟิลด์ |
|---|---|---|
| 1 | Ready | engine: คำ (ชื่อและรุ่น) ส่งเป็นอย่างแรก |
| 2 | Frame | width u32, height u32, bgra: ไบต์ (B G R A แถวบนลงล่าง ยาวพอดี width×height×4) |
| 3 | Url | คำ |
| 4 | Title | คำ |
| 5 | Loading | u8 |
| 6 | Cursor | คำของ `cursor` ใน CSS (`pointer`) |
| 7 | Message | คำที่หน้าเว็บส่ง `window.chrome.webview.postMessage(...)` |
| 8 | EvalDone | id u32, result: คำ (JSON) |
| 9 | NewWindow | url: คำ |
| 10 | Dialog | id u32, kind u8 (0 alert 1 confirm 2 prompt), text: คำ, value: คำ (ค่าเริ่มของ prompt) |
| 11 | Status | คำ (ที่อยู่ของลิงก์ใต้เมาส์) |
| 12 | Log | คำ (console ของหน้า) |
| 13 | Failed | คำ (เปิดหน้าไม่ได้เพราะอะไร) |
| 14 | Gone | - runtime จบ |

## สิ่งที่เว็บเห็น (เจ้านาย 2026-12-18: UA ตรงตามจริง เขียนผ่าน Studio)

เครื่องยนต์ของไผ่บอกทุกเว็บเหมือนกัน ทั้งในเบราว์เซอร์ไผ่และในหน้าเว็บของทุกโปรแกรมที่ใช้ Phai Web Runtime
โปรแกรมไม่เขียนของตัวเอง:

| สิ่งที่เว็บเห็น | ค่า | มาจาก |
|---|---|---|
| `User-Agent` และ `navigator.userAgent` | `Mozilla/5.0 (PLATFORM; rv:153.0) Gecko/20100101 ชื่อโปรแกรม/รุ่น` (`PhaiBrowser/1.0.0`, `PhaiWebRuntime/1.0.0`) ไม่มีชื่อเบราว์เซอร์อื่น | `phai_webview::user_agent(ชื่อ, รุ่น)` |
| `navigator.pdfViewerEnabled`, `plugins`, `mimeTypes` | false, ว่าง, ว่าง | patch ของเครื่องยนต์ (phai-browser patches/servo 0099) |
| `navigator.webdriver` | false | patch 0088 |
| `screen.width/height`, `outerWidth/outerHeight` | ขนาดจอจริงและหน้าต่างจริง | patch 0087 |
| WebGL | ไม่มี (`WebGLRenderingContext` ไม่มีอยู่) | เครื่องยนต์ build โดยไม่มี webgl |

ชื่อและรุ่นที่ใส่ถูกตัดเหลือเฉพาะตัวอักษร ตัวเลข `.` `-` `_` (64 ตัว) จึงไม่มีทางแทรก header อื่น
(test `the_user_agent_is_honest`)

## ตัวเลข (วัด 2026-12-06 บนเครื่องนี้, release)

`cargo test -p phai-webview --release -- --ignored --nocapture`: ภาพ 1280×800 ทั้งภาพผ่าน pipe **253 ภาพต่อวินาที (1035 MB/s)**
มากกว่าจอ 60 ภาพต่อวินาทีหลายเท่า จึงส่งภาพทาง pipe ตรงๆ ไม่ต้องใช้หน่วยความจำร่วมตามที่แผนเขียนไว้ (เรียบกว่า และเหมือนกันทุกระบบ)
ถ้าวันหนึ่งจอ 4K ช้า ค่อยเพิ่มภาพเฉพาะส่วนที่เปลี่ยน

## ฝั่งโปรแกรมและฝั่ง runtime

- โปรแกรม: `WebView::start(&runtime, wake)` แล้ว `send(&Command)`, `events()` (ภาพหลายภาพที่ค้างเก็บแค่ภาพล่าสุด), `eval(script) -> id`
  `wake` ถูกเรียกจาก thread ที่อ่านเหตุการณ์ ให้หน้าต่างตื่นมาดู (phai-ui: `PostMessage`)
- runtime: `Host::stdio(wake)` ได้ `commands` (Receiver) และ `send(&Event)`
- เทสต์ของ crate ใช้ runtime ปลอมบน pipe สองเส้น ตรวจทุกคำสั่งและเหตุการณ์ทั้งสองทาง

## ติดตั้งครั้งเดียว ใช้ทุกโปรแกรม (แผน ว5, 2026-12-06)

- ตัวติดตั้งของ runtime: `phai-browser/dist/PhaiWebRuntime-<รุ่น>-setup.exe` (99 MB, 92 ไฟล์: runtime, Visual C++ runtime,
  ANGLE, GStreamer) ทำด้วย `cargo run --release -p phai-browser --example make_installer -- runtime` ใน phai-browser
  ลงที่ `%LOCALAPPDATA%\Phai\WebRuntime` ไม่ขอสิทธิ์ผู้ดูแลระบบ ไม่มีทางลัด (`Manifest::component`) มีรายการของตัวเองในแอปของ Windows
- phai-pack: `Manifest::folder` (โฟลเดอร์ของตัวเองแทน `Programs\<ชื่อ>`), `component`, `needs` (`web_runtime_need(...)`):
  ตัวติดตั้งของโปรแกรมพกตัวติดตั้งของ runtime ไว้เป็น `needs/...` (ไม่ลงเป็นไฟล์ของโปรแกรม) เครื่องไม่มี runtime ก็ถามแล้วติดตั้งให้ก่อน
  (`/S` ติดตั้งเงียบทั้งคู่)
- Studio Publish: โปรเจกต์ที่มีฟอร์มใช้ `browser` พกตัวติดตั้ง runtime ไปด้วยเอง (หาจาก `PHAI_WEB_RUNTIME_SETUP`, ข้าง Studio
  หรือ `phai-browser/dist` ใกล้ Studio) โฟลเดอร์ portable ไม่มีมัน
- **ลองแล้ว 2026-12-06** (`apps/setup/examples/pack_with_runtime.rs` กับ browser_probe เป็นสองโปรแกรม): เครื่องที่ไม่มี runtime ติดตั้ง
  Probe A เงียบ 6.7 วินาที runtime ลงพร้อมกัน; Probe B 1.4 วินาที runtime ไม่ลงซ้ำ (ไฟล์เดิม); ถอน Probe A แล้ว Probe B ยังเปิดหน้า
  เลขไทยด้วย runtime ได้ (`engine=phai`, ชื่อหน้าและ postMessage ได้ครบ)
- จาก Git Bash ต้องตั้ง `MSYS_NO_PATHCONV=1` ก่อนส่ง `/S` `/D=` `/uninstall` ไม่อย่างนั้น Git Bash แปลงเป็นชื่อโฟลเดอร์ ตัวติดตั้งจึงขึ้นหน้าต่าง
  ถอนด้วย `uninstall.exe /uninstall /S`

## โหมด app: โปรแกรมแบบเว็บเปิดในหน้าต่างของไผ่เอง (แผน ว6, 2026-12-06)

- `apps/webapp` (**phai-webapp**, Phai License 1.1): โปรเจกต์ Studio ฟอร์ม `main_window.phf` มี control `browser` เต็มหน้าต่าง
  `phai-webapp URL [--title ชื่อ] [--icon app.ico]` หน้าเว็บวาดด้วย Phai Web Runtime ไม่ต้องมีเบราว์เซอร์ของผู้ใช้
- Studio: **Build > Run as App** (รันเป็นแอป) build สำหรับเว็บ เปิดเซิร์ฟเวอร์ในเครื่องเหมือน Run in Browser แล้วเปิด phai-webapp
  (ข้าง Studio) ด้วยชื่อแอป (`[package.metadata.phai-web] name` หรือชื่อ package) และไอคอนของโปรเจกต์ ตัวติดตั้งของ Studio ใส่
  phai-webapp.exe ไปด้วยแล้ว
- **ลองแล้ว 2026-12-06** (`cargo test -p phai-studio --bin phai-studio run_as_app_for_real -- --ignored`, `PHAI_WEB_PROJECT`):
  webtest (WebAssembly) build 82 วินาที เปิดใน phai-webapp ภาพหน้าต่างครบ (หัวข้อ ช่องพิมพ์ ปุ่ม "ตกลง" แถบ "พร้อม")
- พบระหว่างทาง: ตัวติดตั้งของ Studio ไม่ได้ใส่ `phai-chart` ข้าง phai-ui โปรเจกต์ที่ใช้ phai-ui ของ Studio ที่ติดตั้งจึง build ไม่ผ่าน
  แก้แล้วใน `apps/setup/examples/make_installer.rs` (ใส่ phai-chart, phai-counter, phai-webview ด้วย) ส่วน phai-data ยังชี้ไป
  `../../../phai-sql` นอก Studio ต้องแก้ต่อ
