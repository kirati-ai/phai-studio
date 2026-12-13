# phai-app รวมเข้า phai-ui: ชั้นหน้าต่างและ event ชั้นเดียว

เจ้านาย 2026-12-10: "ไม่ใช่ละ ฉันกำลังพูดถึง event ของ windows ใน phai-ui", "น่าจะรวมกันได้ ชื่อ phai-ui และไปบอก ลูกๆ ด้วย"

## ทำไม

วันนี้ event ของระบบมีสองชุด แยกกันโต แต่ละชุดขาดคนละอย่าง:

| ชั้น | ที่อยู่ | ใครใช้ | WM_* ที่รับ (2026-12-10) |
|---|---|---|---|
| phai-ui (`win.rs` 5,440 บรรทัด) | Studio | ตัว Studio, รีโมทไผ่, สตูดิโอฐานข้อมูลไผ่, HELIX, admin, sample... | 83 |
| phai-app (`win.rs` 2,262 + `wl.rs`) | phai-os | เบราว์เซอร์ไผ่, สำนักงานไผ่ (bai, khlui, plong, san), แอปของ phai-os (calc, center, files, help, notes, roles, users, view, win), phai-rak, phai-ui-os | 51 |

- มีแต่ phai-app: WM_DPICHANGED, WM_DISPLAYCHANGE, WM_QUERYENDSESSION/WM_ENDSESSION, WM_POINTER* (สัมผัส), WM_APPCOMMAND,
  WM_XBUTTON*, WM_IME_STARTCOMPOSITION, WM_ENTERSIZEMOVE/WM_EXITSIZEMOVE, WM_SYSCHAR, WM_NCLBUTTON*; และ Wayland ทั้งหมด
- มีแต่ phai-ui: คลิปบอร์ด (WM_CUT/COPY/PASTE/CLEAR), MDI, WM_POWERBROADCAST, WM_CONTEXTMENU, WM_GETMINMAXINFO, WM_DROPFILES, ถาด (tray)...
- เบราว์เซอร์ไผ่เติม event ทีละชุดลง phai-app เท่านั้น (`phai-os/crates/phai-app/docs/events.md`) โปรแกรมของ phai-ui ไม่ได้อะไรเลย

ชั้นเดียว = รายการเดียว ชื่อเดียว (Program/Ev) โปรแกรมเขียนครั้งเดียว และ event ที่เติมครั้งหนึ่งถึงทุกโปรแกรม

## ผลที่ต้องการ

**phai-ui** เป็นชั้นหน้าต่างชั้นเดียวของทุกโปรแกรมไผ่:
- `phai_ui` เดิม: ฟอร์ม Win32 (control ของ Windows) อยู่ครบ API ไม่เปลี่ยน
- `phai_ui::app` ใหม่: ฟอร์มที่วาดเอง (phai-surface) บน Windows (`win.rs`) และ Wayland (`wl.rs`) คือ phai-app ทั้งก้อน ยกมา ไม่เขียนใหม่
  (สัมผัส taskbar buffer ไปด้วย) `Program`, `Ev`, `run` ชื่อเดิม
- `phai_ui::sys`: รายการ event ของระบบชุดเดียว แปลงข้อความ WM_* / Wayland เป็นชื่อเดียวกัน ทั้งสองแบบฟอร์มเรียกที่นี่
- `docs/events.md` ย้ายมาที่ Studio คอลัมน์: ฟอร์ม Win32, ฟอร์มวาดเอง บน Windows, บน Wayland; `phai-studio check` เตือนเมื่อรายการกับโค้ดไม่ตรง

## ลำดับ

| ขั้น | งาน | เสร็จเมื่อ |
|---|---|---|
| ม0 | แจ้งลูก ๆ, หยุดเพิ่ม event ใน phai-app ระหว่างย้าย (เติมลงรายการแทน) | ทุก session ที่ทำงานอยู่ตอบรับ |
| ม1 | ย้าย `events.md` มาที่ `docs/events.md` เพิ่มคอลัมน์ฟอร์ม Win32 ไล่ `win.rs` ของ phai-ui ทุกแถว | ทุกแถวบอกสามคอลัมน์ |
| ม2 | ของที่ phai-app พึ่งใน phai-os ย้ายลงมาที่ Studio: keycode/keymap ของ `phai-input` (US, เกษมณี), ส่วน client ของ `phai-wayland` (wire protocol), ที่ phai-app ใช้จาก `phai-display` (`look`, `canvas`, `shell::text_k`, `wallpaper`, `icon_keyed`: การวาดของฟอร์ม เข้า phai-surface) phai-os เปลี่ยนไปใช้จาก Studio | phai-os build และเทสต์ผ่าน, Studio ไม่พึ่ง phai-os |
| ม3 | ยก phai-app เข้า `phai_ui::app` (git mv ประวัติ, เทสต์ย้ายตาม); phai-ui-os รวมเข้าด้วย; `phai-os/crates/phai-app` เหลือ `pub use phai_ui::app::*` หนึ่งรุ่น ลูกไม่ต้องแก้ทันที | ทุกลูก build ผ่านโดยไม่แก้โค้ด |
| ม4 | `phai_ui::sys`: ทั้งฟอร์ม Win32 และฟอร์มวาดเองรับ event ผ่านที่เดียว ฟอร์ม Win32 ได้ของที่ขาด (DPI, ปิดเครื่องแล้วบันทึกก่อน, สัมผัส, ปุ่มสื่อ/ปุ่มข้างเมาส์, IME, ย่อขยาย) ฟอร์มวาดเองได้ของที่ขาด (คลิปบอร์ดผ่านระบบ, พลังงาน, ถาด) | เทสต์ของแต่ละแถวใน events.md |
| ม5 | ลูกเปลี่ยน Cargo.toml จาก phai-app เป็น phai-ui (ทีละโปรเจกต์ โดย session ของมันเองหรือ Studio ตามข้อ 7) แล้วลบตัวส่งต่อ | ไม่มีใครพึ่ง phai-app |
| ม6 | ไล่แถว "ยัง" ใน events.md ให้หมด ทั้ง Windows และ Wayland (คำขอของเบราว์เซอร์ไผ่ 2026-12-10) | ทุกแถว "ทำแล้ว" หรือมีเหตุผลที่เจ้านายรับ |

## ถ้า... (คิดไว้ก่อน)

- **phai-os มีงานค้างที่ยังไม่ commit ใน phai-app** (2026-12-10: `lib.rs`, `win.rs`): ม2-ม3 เริ่มหลัง session นั้น commit; ไม่แตะไฟล์ที่คนอื่นแก้ค้าง
- **Studio พึ่ง phai-os** (phai-ui-os พึ่ง phai-app อยู่วันนี้): ม2 ตัดทิศนี้ทิ้ง ของที่ phai-os ใช้ร่วมย้ายมาเป็น crate ของ Studio (MIT) phai-os พึ่ง Studio ทางเดียว
- **โปรแกรม Windows ไม่อยากได้ Wayland:** `wl.rs` อยู่ใต้ `cfg(unix)`, Win32 ใต้ `cfg(windows)` ขนาดโปรแกรมไม่โต
- **ชื่อชนกัน** (`phai_ui::Event` ของฟอร์ม Win32 กับ `Ev` ของ phai-app): อยู่คนละ module ก่อน ม4 รวมเป็นชื่อเดียวโดยเก็บชื่อเก่าเป็น alias หนึ่งรุ่น
- **รีโมทไผ่ปักรุ่น phai-ui (rev 75c39ab):** ไม่กระทบจนกว่าจะย้ายมาใช้ Studio รุ่นนี้ (เรื่องเดิมใน check)
- **ข้อความที่ไม่มีใครรับ:** ยังส่งให้ `DefWindowProcW` ตามเดิม รายการบอกว่าไม่รับเพราะอะไร
- **ทดสอบ Wayland:** บน VM Alpine-Phai ที่ใช้ร่วม ดู `VBoxManage list runningvms` ก่อน และปิดเฉพาะที่ตัวเองเปิด

## ที่ phai-os ขอให้รักษา (session ของ phai-os ตอบ 2026-12-10)

phai-app ไม่มีงานค้างแล้ว (lib.rs/win.rs ที่ค้างเป็นของเบราว์เซอร์ไผ่ commit แล้ว: e8e47f7, 70b25f0, 3e3e24c) Studio เริ่มได้

- **ก. ฉากไผ่ (`phai-display/src/bamboo.rs`)** เปลี่ยนมากคืนนี้ (`Grove`, `Wind`, `frost`, ม่านหน้าเข้าสู่ระบบ) ถ้า ม2 ยก wallpaper
  ให้ยกหลัง commit ของ phai-os ไม่ใช่จาก HEAD วันนี้; main.rs ใช้ `Grove::new/frame/size`, `bamboo::frost`; `boot_ground` และ phai-splash ใช้ `bamboo::grove`
- **ข. phai-clean** ระบุไฟล์เฉพาะ Windows ตาม path (`WINDOWS_ONLY = ["phai-app/src/win.rs", "phai-app/src/taskbar.rs"]`, `SYSTEM_LIBS` มี
  `imm32` `ole32`) ย้ายแล้วกฎ 6 ต้องยังหาโค้ดเฉพาะ Windows ใน crate ของ Studio เจอ; รัน `cargo run -p phai-clean` หลัง ม2/ม3 (iso-build.sh หยุดเมื่อไม่ผ่าน)
- **ค.** งบขนาดของกฎ 5 คือ 1 GB โปรแกรมตอนนี้ 50 MB ขนาดไม่ใช่ปัญหา
- **ง. phai-wayland:** ย้ายเฉพาะฝั่ง client ฝั่ง server (`server.rs`) กับตารางที่สร้างจาก `desktop/protocol/*.xml` ใช้ร่วมสองฝั่ง: ตัวสร้างต้องมีตัวเดียว
- **จ. phai-input:** phai-display ใช้ `Keyboard`, `Press`, KEY_*, evdev, touchpad, uinput บน Linux: ทิ้ง `pub use` ใน phai-input หนึ่งรุ่น
  ให้ phai-display และ phai-initramfs build ได้โดยไม่แก้
- **ฉ. CD ของ Linux** build สำหรับ x86_64 และ aarch64-unknown-linux-musl ผ่าน path ไป ../phai-studio แบบออฟไลน์: ของที่ย้ายต้อง build บน musl
  ได้ และไม่มี crate ใหม่จากข้างนอก

## ที่เบราว์เซอร์ไผ่ใช้ ต้องคงชื่อผ่านตัวส่งต่อ (session ของเบราว์เซอร์ไผ่ตอบ 2026-12-10)

ไม่มีงานค้างใน phai-app หยุดเพิ่ม event แล้ว (ของใหม่เป็นแถวใน events.md) ของที่ทำไว้: ec5cf50, 3e3e24c, 70b25f0, e8e47f7, 9f120e4
(phai-os main ยังไม่ push) ชื่อที่ phai-browser ใช้และต้องอยู่ครบหลัง ม3 (หรือบอกชื่อใหม่ก่อนเปลี่ยน):
`Program::{app_command, takes_files, files_dropped, system_dark, text_menu, notification_clicked}`,
`phai_app::{set_progress, Progress, notify, in_front, mods, win::clipboard_text, taskbar::set_jump_list, taskbar::Task}`
สคริปต์ทดสอบด้วยการแตะจริง (InjectTouchInput) และ WM_ENDSESSION: `touch.ps1`, `endsession.ps1` อยู่ที่ scratchpad ของ session นั้น
ขอให้ยกเข้า `tests/` ของ phai-ui ตอน ม4 IME_AT ยังไม่ได้ลองกับ IME จริง

## สถานะ (2026-12-10 ดึก; เจ้านาย: "ทำเลยทุก มxxx", "ฉันอยากให้ phai-ui รองรับทั้ง windows และ linux")

- **ม0 ทำแล้ว:** phai-os, เบราว์เซอร์ไผ่, สำนักงานไผ่ รับทราบ หยุดเพิ่ม event ใน phai-app
- **ม1 ทำแล้ว** (99c5516; phai-os 333778b)
- **ม3 ทำแล้ว** (aeabbfd, 7deb7d9; phai-os 6a5705a): ทำก่อน ม2 เพราะ ม2 รองานค้างของ phai-os ชื่อ module คือ `phai_ui::drawn` (ไม่ใช่ `app`:
  `phai_ui::app` เป็น Application ของฟอร์ม Win32 อยู่แล้ว) และ phai-ui-os รวมเป็น `phai_ui::os` ซึ่งบน Linux คือชื่อของ phai-ui เอง
  ระหว่างนี้ `phai_ui::drawn` ยังพึ่ง phai-display, phai-wayland, phai-input ของ phai-os (เหมือนที่ phai-ui-os พึ่ง phai-app มาก่อน) ม2 ตัดทิ้ง
- **ม4 ส่วนแรกทำแล้ว** (2676771): DPI, ปิดเครื่อง, จอหาย, taskbar, keep awake ที่เหลืออยู่ในลำดับของ docs/events.md
- **ม5:** phai-os 9 โปรแกรม (ebc8c54), รากไผ่ (phai-rak c47bfaa) ทำแล้ว; สำนักงานไผ่ (bai, khlui, plong, san) และเบราว์เซอร์ไผ่ ให้ session
  ของมันเปลี่ยนเอง (มีงานค้างอยู่) แล้วจึงลบ phai-app และ phai-ui-os
- **ม2 ไม่ต้องรอแล้ว** (session ของ phai-os, 2026-12-13): ม่านหน้าเข้าสู่ระบบ commit แล้วใน phai-os (05f3dc6, 3dffe93) และ phai-display
  ไม่มีงานค้างที่ยังไม่ commit; ข้อ "ก. ฉากไผ่" ด้านล่างยังถือ (ยก wallpaper/bamboo.rs มาทั้งไฟล์ ไม่เขียนใหม่) session ของ Studio เริ่ม ม2 ได้
- **ม6** ต่อเนื่อง
