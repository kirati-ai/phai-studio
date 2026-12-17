# ตัวถอด HEVC (H.265) ของ Phai Studio

`crates/phai-hevc` ถอดวิดีโอ HEVC ที่เขียนจากสเปก **ITU-T H.265 (V11, 01/2026)** เอง (ฟรีจาก ITU) Rust ล้วน ไม่มี
`unsafe` ไม่ได้ดูโค้ดของใคร (ไม่ใช่ libde265, ffmpeg หรือ HM) ใช้ถอดรูป HEIC (รูปของโทรศัพท์, docs/heic.md) และเป็นฐานของ H.265 ใน
phai-video ของ phai-os ต่อไป สเปกกับไฟล์ทดสอบเก็บนอก git ที่ `D:\Project.Rust\specs-dl\h265\`

## ถอดอะไรได้

ภาพแบบ intra (I slice) ทุกแบบที่สเปกมี: ภาพนิ่ง (Main Still Picture), รูป HEIC และเฟรมหลักของวิดีโอ

- 8 ถึง 16 บิต, ขาวดำ 4:0:0, 4:2:0, 4:2:2, 4:4:4; profile Main, Main 10, Main Still Picture และเครื่องมือของ range extension
  (transform skip ถึง 32×32 พร้อมหมุนและ context ของมันเอง, implicit RDPCM, extended precision, persistent Rice, bypass
  alignment, cross-component prediction, chroma QP offset list)
- ทำนายภายในภาพทั้ง 35 แบบ, DCT 4-32 และ DST 4×4, scaling list, PCM, CU แบบไม่สูญเสีย (transquant bypass)
- tile, wavefront (WPP), dependent slice segment, deblocking และ SAO
- ตัดตาม conformance window, ส่งเลขสีของ VUI (H.273) และช่วงสีให้ผู้อ่าน
- `parse_hvcc` อ่านกล่อง `hvcC` ของ ISO/IEC 14496-15, `decode_image` ถอดรายการรูปหนึ่งของ HEIF

ภาพที่มี P หรือ B slice (การทำนายข้ามภาพ) ปฏิเสธเป็น `Unsupported` และนับไว้ใน `Decoder::skipped`: นั่นคืองานต่อของ
phai-video เมื่อย้าย H.265 ทั้งเรื่องมาที่นี่ ส่วน screen content, multilayer และ 3D extension ปฏิเสธ

## ตรวจกับอะไร

- **ชุดทดสอบความถูกต้องของ ITU (H.265.1, HEVC_v1 ทั้ง 147 ชุด):** ทุกภาพ intra ที่มี SEI decoded picture hash
  (MD5, CRC หรือ checksum ของภาพที่ถอดก่อนตัด) ต้องตรง: **364 ภาพตรงทุกภาพ ไม่มีภาพที่ไม่ตรง** ครอบคลุม PCM ทุกขนาด,
  deblocking, SAO, delta QP แบบสุ่ม, WPP ทั้ง 8 และ 10 บิต, dependent slice, entry point, transform skip, sign data hiding,
  scaling list, CU ไม่สูญเสีย, constrained intra, ภาพขนาดแปลกที่ไม่เต็ม CTB (PICSIZE_A-D)
- tile (TILES_A/B) และ conformance window (CONFWIN_A) ถอดได้ไม่ error แต่ชุดนั้นไม่มี SEI hash และมีภาพ inter จึงยังไม่ได้ตรวจค่า
- ชุดที่ทุกภาพเป็น intra เทียบ MD5 ของผลทั้งเรื่องกับไฟล์ `.md5` ของ ITU ด้วย (ผลที่ตัดแล้ว): IPRED_A/B/C (ทำนายทุกแบบทุกขนาด),
  MAXBINS_A, SAO_H, ipcm_A-E ตรงทั้ง 10 ชุด
- สตรีม HEVC ของไฟล์ทดสอบ HEIF ของ Nokia (`PHAI_HEVC_CONF=D:\Project.Rust\specs-dl\heif\nokia-bitstreams`, ไฟล์ `.265`):
  ภาพ intra ที่มี hash 48 ภาพตรงทุกภาพ
- `writer.rs` (ซ่อนไว้ ใช้ในเทสต์): เขียนรูปที่เป็น PCM ล้วน ทุก chroma format และ 8-16 บิต ด้วยตัวเข้ารหัส CABAC ตาม H.264 9.3.4.2;
  เทสต์ `pcm_pictures_of_every_format_come_back_as_written` ถอดกลับได้ตรงทุกตัวอย่าง จึงตรวจ 4:2:2, 4:4:4, 12-16 บิต และบิตของ
  chroma ที่ต่างจาก luma ได้ในส่วนที่ไม่ผ่าน transform (phai-image ใช้มันสร้างไฟล์ HEIC ของเทสต์, docs/heic.md)
- `cargo test -p phai-hevc` (ราว 35 วินาที): ตรวจถึงภาพ intra ที่ 3 ของแต่ละชุด; `PHAI_HEVC_ALL=1` ตรวจทุกภาพ;
  `PHAI_HEVC_ONLY=ชื่อ` เลือกชุด; `PHAI_HEVC_CONF` บอกที่อยู่ของไฟล์ (ไม่มีไฟล์ เทสต์บอกแล้วผ่าน)
- **ชุดของ range extension ของ ITU (RExt ทั้ง 49 ชุด**, `D:\Project.Rust\specs-dl\h265\rext\x`, ให้ `PHAI_HEVC_CONF` ชี้ไป):
  ภาพ intra ที่มี hash **174 ภาพตรงทุกภาพ** และชุด intra ล้วน **27 ชุดตรงกับ MD5 ของ YUV ทั้งเรื่อง**: 4:0:0/4:2:0/4:2:2/4:4:4
  8-16 บิต, extended precision, high throughput (bypass alignment), transform skip ถึง 32 ทั้งหมุนและ context, implicit และ
  explicit RDPCM, persistent Rice, cross-component prediction, chroma QP offset list, scaling list, IPCM, WPP กับ tile
  - เจอแล้วแก้: cross-component prediction ที่ 16 บิต (8-324) คำนวณ `rY << BitDepthC` ใน 32 บิตจนบิตบนหาย 15 ภาพไม่ตรง:
    ทำใน 64 บิตแล้วตรงทุกภาพ; เทสต์ MD5 ทั้งเรื่องเรียงภาพตาม POC ในแต่ละ sequence (ชุด GENERAL ต่อ 8 sequence กัน)

## ไม่ไว้ใจไฟล์

ทุกค่าใน parameter set ตรวจกับช่วงของสเปกก่อนใช้จองอะไร; ภาพใหญ่ไม่เกิน level 6.2 (35,651,584 จุด) หรือขีดที่ผู้เรียกให้
(`Decoder::with_limit`); ทุกวงวนจำกัดด้วยขนาดของ block ที่อ่าน; ข้อมูลหมดก่อนจบ, slice ที่วิ่งเกินภาพ, CTB ที่ถอดซ้ำ, ค่า
QP หรือสัมประสิทธิ์นอกช่วง ได้ `Error` ไม่ panic (release ของ Studio เป็น `panic = "abort"` จึงต้องไม่ panic เลย);
`broken_streams` ตัดและเปลี่ยนไบต์ของชุดทดสอบ (`PHAI_FUZZ_ROUNDS` เพิ่มรอบได้)

## ไฟล์

`bits.rs` (อ่านบิต ยกจาก H.264 ของ phai-video), `params.rs` (SPS, PPS, VUI, HRD, scaling list, RPS, tile และ z-scan),
`slice.rs` (หัว slice), `cabac.rs` (เครื่อง CABAC ยกจาก H.264 กับตาราง context ของ HEVC), `ctu.rs` (ข้อมูล slice: SAO,
coding tree, CU, PCM, transform tree, residual และการสร้างภาพ), `intra.rs`, `transform.rs`, `filter.rs` (deblocking, SAO),
`hash.rs` (SEI hash, MD5 ยกจากเทสต์ของ phai-av1), `tests.rs`
