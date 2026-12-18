# `.phj` และ `.phw`: ไฟล์ project และ workspace ของ Phai Studio

ทุก project Rust ของ Phai มีไฟล์ project ของ Phai Studio อยู่ใน folder (เจ้านาย 2026-12-01:
"แต่ละตัวที่เป็น rust ต้องมีไฟล์ project ของ phai studio ใน folder ด้วย") ไฟล์นี้ทำหน้าที่แบบเดียวกับ
`.csproj` และ `.sln` ของ Visual Studio คือดับเบิลคลิกใน Explorer แล้วเปิดใน Phai Studio ได้เลย และบอกว่า project นี้คืออะไร

- **`<ชื่อ>.phj`** (Phai proJect): หนึ่งไฟล์ต่อหนึ่ง project วางไว้ข้าง `Cargo.toml` ถ้ามีหลายไฟล์ Studio เลือกไฟล์ที่ชื่อเหมือน folder ก่อน
- **`<ชื่อ>.phw`** (Phai Workspace): รวมหลาย project ให้เปิดพร้อมกัน เช่น `D:\Project.Rust\Phai.phw`

ทั้งสองไฟล์เป็นข้อความแบบ TOML ส่วนเล็ก ๆ (UTF-8) อ่านได้ด้วยตาและ git เก็บประวัติได้ ค่าที่ `Cargo.toml` เก็บอยู่แล้ว
(icon ใน `[package.metadata.phai]`, ค่าของเว็บแอปใน `[package.metadata.phai-web]`, เวอร์ชัน) ยังอยู่ที่เดิม ไม่เก็บซ้ำ

## `.phj`

```toml
# Phai Studio project: double-click to open it in Phai Studio (docs/phaiproject.md in phai-studio).
language = "rust"
name = "Phai OS"
about = "ระบบปฏิบัติการของ Phai (Alpine + Rust) สองรุ่น: Phai Server และ Phai Desktop"
cargo = "Cargo.toml"
open = "crates/phai/src/main.rs"
repository = "https://github.com/kirati-ai/phai-os"
```

| key | ความหมาย | ถ้าไม่ใส่ |
|---|---|---|
| `language` | ภาษาของ project อยู่บนหัวไฟล์ (เจ้านาย 2026-12-13): `rust` โปรแกรม Windows และ Linux, `rust-web` Rust บนเว็บ (WebAssembly, PWA), `phs` เว็บไซต์ภาษาไผ่ New Project ให้เลือกภาษาก่อน (ช่องข้างช่องค้นหา) แล้วเขียนให้ Start (F5) ทำตามนี้: `phs` รัน `phs dev`, `rust-web` สร้างสำหรับเว็บ ทั้งสองเปิดในหน้าต่างของ Phai Web Runtime | `phs` ถ้า Cargo.toml มี `[package.metadata.phs]` ไม่อย่างนั้น `rust` |
| `name` | ชื่อที่คนอ่าน ไทยหรืออังกฤษก็ได้ แสดงในหน้าต่าง Project | ชื่อ folder |
| `about` | บรรทัดเดียวบอกว่า project นี้คืออะไร | ว่าง |
| `cargo` | `Cargo.toml` ของ project (crate หรือ workspace) นับจาก folder ของ `.phj` | `Cargo.toml` ใน folder นั้น หรือ folder ที่อยู่สูงขึ้นไป |
| `open` | ไฟล์ที่เปิดก่อน เป็นฟอร์มหรือไฟล์โค้ดก็ได้ นับจาก folder ของ `.phj` | ฟอร์มหลัก (`main_window`) ถ้าไม่มีก็ฟอร์มแรก ถ้าไม่มีก็ `src/main.rs` ถ้าไม่มีก็ `Cargo.toml` |
| `repository` | ที่เก็บ source เช่นหน้า GitHub | ว่าง |
| `icons` | โฟลเดอร์ไอคอน SVG ของไผ่ (docs/phaiform.md "ไอคอนของโปรเจกต์") | `icons` |
| `cursors` | โฟลเดอร์ cursor SVG ของไผ่ ชื่อไฟล์เป็นคำของ `cursor` ใน CSS (`pointer.svg`) มีจุดชี้ในคอมเมนต์ `hotspot X Y` | `cursors` |
| `family` | `"false"` สำหรับโปรเจกต์ที่ไม่ใช่ตระกูลไผ่ (งานของลูกค้า เช่น HELIX): ไม่ใช้ใบอนุญาตไผ่ และการตรวจ workspace (`phai-studio check`) ไม่มองหา `LICENSE` ของมัน | ว่าง = ตระกูลไผ่ |

Studio ข้าม key ที่ไม่รู้จัก ไฟล์ที่ Studio รุ่นใหม่กว่าเขียนจึงยังเปิดในรุ่นเก่าได้ New Project เขียน `<folder>.phj` ให้ทุกครั้ง

## `.phw`

```toml
name = "Phai"
about = "ไผ่ดิจิทัล ให้เป็นวิทยาทาน"

[[project]]
path = "phai-studio/phai-studio.phj"

[[project]]
path = "phai-sql"
```

- `name` และ `about` อยู่บนสุด ตามด้วย `[[project]]` หนึ่งตาราง ต่อหนึ่ง project
- แต่ละตารางมี `path` ได้หนึ่งค่า ชี้ไปที่ไฟล์ `.phj` หรือ folder นับจาก folder ของ `.phw` ใช้ `/` หรือ `\` ก็ได้ และใส่ path เต็มก็ได้
- project ที่หาไม่เจอจะถูกข้ามและแจ้งไว้ที่แถบสถานะ project ที่เหลือยังเปิดได้ตามปกติ
- `phai-studio check` ดูด้วยว่าทุก project ของตระกูลไผ่ที่เป็น repository ของตัวเอง (มี `.git`) มี `LICENSE` ตรงกับ `LICENSES/Phai-License-1.1.md` ของ Studio (CRLF กับ LF นับว่าเหมือนกัน) project ที่ `.phj` บอก `family = "false"` และ folder ที่อยู่ใน repository อื่นไม่ถูกตรวจ

## ใน Phai Studio

- **เปิด:** ดับเบิลคลิกไฟล์ใน Explorer (ตัวติดตั้งลงทะเบียน `.phj` และ `.phw` พร้อม icon), File > Open > Workspace..., หรือพิมพ์ชื่อไฟล์ต่อท้ายคำสั่ง `phai-studio`
  ถ้ามี Phai Studio เปิดอยู่แล้ว ไฟล์จะไปเปิดในหน้าต่างนั้น
- **หน้าต่าง Project ของ workspace:** บนสุดเป็นชื่อ workspace ข้างใต้เป็นแต่ละ project project ที่กำลังทำงานอยู่กางไฟล์ออกมา
  project อื่นพับไว้แต่มีลูกศรให้กาง กางเมื่อไรจึงอ่านไฟล์ของ project นั้น workspace ใหญ่จึงแสดงได้ทันที (ดับเบิลคลิกที่ project = เปิด project นั้น)
- **เปิด project เดี่ยว** (ดับเบิลคลิก `.phj`): หน้าต่าง Project เป็นต้นไม้ของ project นั้น หัวต้นไม้ใช้ `name` จาก `.phj`
- **ปิด workspace:** เปิด project ที่อยู่นอก workspace หรือสั่ง File > Close Project
- **File > Recent Projects** จำไฟล์ `.phw` ได้ด้วย

โค้ดอยู่ที่ `apps/studio/src/projfile.rs` (อ่านและเขียนไฟล์ มีเทสต์), `explorer.rs` (หน้าต่าง Project) และ `main.rs`
(`open_any`, `open_workspace`) icon วาดด้วย `apps/studio/art/make_project_icons.py`

## วิธี build ของโปรเจกต์เอง — `[package.metadata.phai.build]` (2026-12-04)

โปรเจกต์ที่ต่อยอดจากงานใหญ่ที่ build ไว้แล้ว (Phai Browser บน Servo) บอก Studio ได้ว่า build ที่ไหน ต้องมีอะไรใน PATH
และต้องเป็น Release เสมอ เมนู Build ของ Studio จึงใช้ของที่ build ไว้แล้ว เร็วเท่าสคริปต์ของโปรเจกต์เอง
(เจ้านาย: "ถ้า build ผ่าน phai studio จะเร็วนะ") ใน workspace ใช้ `[workspace.metadata.phai.build]`:

```toml
[workspace.metadata.phai.build]
target_dir = "servo/target"        # CARGO_TARGET_DIR นับจากโฟลเดอร์โปรเจกต์
path = "C:/Program Files/LLVM/bin; servo/target/dependencies/gstreamer/1.0/msvc_x86_64/bin; C:/Users/${USERNAME}/.local/bin"
release = true                     # Release เสมอ (Debug ของ Servo ใช้เวลาเป็นชั่วโมง)
hide_folders = false               # ไม่แตะ RUSTFLAGS: เปลี่ยนเมื่อไร build ใหม่ทั้งหมด

[workspace.metadata.phai.build.env]
LIBCLANG_PATH = "C:/Program Files/LLVM/lib"
```

`${NAME}` คือค่าตัวแปรแวดล้อม; โปรเจกต์ที่มีค่าเหล่านี้ Studio ไม่ build Debug ล่วงหน้าให้ตอนเปิดฟอร์ม
(โค้ด: `apps/studio/src/cargo.rs` `BuildSetup`) Cargo ทำงานจากโฟลเดอร์โปรเจกต์เสมอ ห้ามจากโฟลเดอร์ย่อยอย่าง `servo/`
ที่มี `.cargo/config.toml` ของตัวเอง (ค่าต่างกันทำให้ build ใหม่ทั้งหมด)
