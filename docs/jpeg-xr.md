# JPEG XR ใน Phai Studio

ตัวอ่าน JPEG XR (`.jxr`, `.wdp`, `.hdp`) ของ Phai อยู่ใน crate `phai-image` ของ Studio
(`crates/phai-image/src/jxr/`) เขียนจากสเปก **ITU-T T.832 (06/2019) | ISO/IEC 29199-2** ล้วน ๆ
ไม่ได้ห่อโปรแกรมของใคร ไม่ได้ดูโค้ดของใคร (Rust, ไม่มี `unsafe`) ทุกโปรแกรมที่ทำด้วย Studio จึงเปิดรูป JPEG XR
ได้เหมือนกันทุกระบบ ไม่ต้องพึ่ง WIC ของ Windows อีก: PictureBox ของ phai-ui ไม่ส่ง JPEG XR ให้ Windows แล้ว
(`crates/phai-ui/src/picture.rs`)

สเปกเก็บไว้นอก git ที่ `D:\Project.Rust\specs-dl\jpeg-xr\` (PDF จาก itu.int, ที่มาเขียนใน `SOURCE.txt`)
เจ้านายอนุญาตให้โหลด (2026-12-16: "อนุญาตโหลด ITU-T T.832 ได้เลย")

## อ่านอะไรได้

| ส่วน | อ่านได้ |
|---|---|
| ไฟล์ (Annex A) | ไฟล์ `II 0xBC` และ codestream เปล่า (`WMPHOTO`); alpha แบบแยกไฟล์ย่อย (ALPHA_OFFSET) และแบบสลับในชั้นเดียวกัน; การหมุนและพลิก SPATIAL_XFRM_PRIMARY ทั้ง 8 แบบ |
| การเข้ารหัส | lossless และ lossy, overlap 0, 1, 2, เรียงแบบ spatial และ frequency, tiles แบบ soft และ hard, index table, ทุกแถบ (DC, LP, HP, flexbits, TRIM_FLEXBITS), windowing |
| สีภายใน | 4:0:0 (เทา), 4:2:0, 4:2:2, 4:4:4, YUVK (CMYK) |
| สีที่ออก | เทา, RGB (รวม BGR 5-5-5, 5-6-5, 10 บิต), CMYK, ขาวดำ 1 บิต; 8 และ 16 บิตต่อสี; alpha แบบปกติและแบบคูณไว้ (PBGRA) |

ผลเป็น RGBA 8 บิตแบบอื่น ๆ ของ phai-image (16 บิตเอาไบต์บน, CMYK เป็น RGB แบบตรง ๆ อย่าง TIFF)

**ยังไม่อ่าน** (ให้ error ชัดเจน ไม่ส่งต่อให้ Windows): รูปช่วงสว่างกว้าง (half float 16 บิต, float 32 บิต,
fixed point, RGBE) และผลแบบ NCOMPONENT และ YCC

## ตรวจกับ Windows อย่างไร

`tests/data/make_jxr.ps1` ให้ตัวเข้ารหัส JPEG XR ของ Windows เขียนไฟล์ทุกแบบที่มันทำได้ (43 ไฟล์ ทั้งเรียงแบบ frequency ที่มันทำเป็นปกติ และแบบ spatial เมื่อสั่ง) แล้ว
`wic_decode.ps1` และ `wic_raw.ps1` เขียนสิ่งที่ Windows ถอดได้ `tests/jxr.rs` เทียบทีละไฟล์:

- RGBA ทุกพิกเซล **ตรงกับ Windows** 40 ไฟล์ (รวมการหมุน 7 แบบ) และ `w_gray16.jxr` ต่างไม่เกิน 1
  เพราะ Windows ทำเทา 16 บิตเป็น 8 บิตด้วยวิธีของมันเองที่ปัดขึ้นบ้างลงบ้างตามที่
- ค่า 16 บิต (เทาและ RGB48) และค่า C, M, Y, K ก่อนเป็น 8 บิต **ตรงกับของ Windows ทุกค่า**
- CMYK เป็น RGB: Windows ผ่าน colour profile, phai-image ทำแบบตรง ๆ (เหมือน TIFF) จึงเทียบที่ค่า CMYK
- `w_float.jxr` (float, Windows เปิดได้): phai-image ปฏิเสธ และ PictureBox ไม่ส่งให้ Windows

- **ยังไม่มีไฟล์ของ Windows ให้เทียบ**: hard tiling (ตัวเข้ารหัสของ Windows ทำไม่ได้) ส่วนนี้ตรวจกับสเปกอย่างเดียว

`tests/odd.rs` ใส่ไฟล์ JPEG XR 12 แบบลงใน fuzz: ตัดทุกความยาว, เปลี่ยนไบต์สุ่ม, ขนาดใหญ่เกินที่ยอม
รอบยาว (`PHAI_FUZZ_ROUNDS=3000`, release, 46 ไฟล์ทุกชนิด) ผ่าน 112.7 วินาที ไม่มี panic หรือค้าง; ไฟล์เล็กขอหน่วยความจำของรูปใหญ่ไม่ได้
(ทุก macroblock ต้องมีอย่างน้อยหนึ่งบิตในไฟล์) และระหว่างถอด ค่าที่ใช้แล้วคืนหน่วยความจำทันที

## ที่ Windows ต่างจากตัวอย่างในสเปก (และ Phai ทำตาม Windows)

1. **การขยายสี 4:2:0 และ 4:2:2** สเปกบอกว่าเลือกวิธีเองได้ (9.10.3.2: ตัวกรอง 2 จุดเป็นเพียงตัวอย่าง)
   Windows ใช้ตัวกรอง 4 จุด (-2, 9, 28, -3) / 32 กับสีที่อยู่กลางระหว่างจุด (CHROMA_CENTERING 2 ที่มันเขียน)
   ขอบซ้ำจุดสุดท้าย, 4:2:0 ทำแนวตั้งก่อนแล้วปัดครั้งเดียวหลังทั้งสองแนว Phai ใช้แบบเดียวกันจึงได้พิกเซลเท่ากัน
   ตำแหน่งอื่นใช้ตัวกรองของสเปก (ตาราง 180, 181)
2. **ทิศทำนาย HP (CalcHPPredMode)** ข้อความสเปกให้ดูค่า LP หลัง dequantize แต่ Windows ดูค่าก่อน dequantize
   ต่างกันเมื่อ quantizer ของ luma กับ chroma ไม่เท่ากัน (`w_freq.jxr` มี macroblock แบบนี้หนึ่งอัน) Phai ทำตาม
   Windows เพราะไฟล์ที่มีอยู่จริงทั้งหมดเขียนโดยตัวเข้ารหัสที่คิดแบบนั้น
3. **สเปกที่อ่านแล้วดูผิด**: ตารางการ overlap ระดับแรกของ hard tile เขียนมุม tile เป็น `Tx = 1..NumTileCols-2`
   Phai กรองมุมของทุก tile (ภาพทั้งหมดเป็นพื้นที่เดียวสำหรับ soft tile, แต่ละ tile แยกกันสำหรับ hard tile)

## โครงโค้ด

| ไฟล์ | ทำอะไร |
|---|---|
| `jxr/mod.rs` | ไฟล์และ IFD, IMAGE_HEADER, index table, ลำดับ packet (spatial/frequency), การขยายสีและการแปลงสีจนเป็น RGBA, การหมุน |
| `jxr/coder.rs` | หนึ่ง image plane: header, QP ของ tile, MB_DC / MB_LP / MB_CBPHP / MB_HP / flexbits พร้อมตาราง VLC ที่ปรับตัว, การทำนายและ dequantize, การสร้างภาพสองระดับ |
| `jxr/recon.rs` | transform ผกผัน (ICT 4x4, 2x2, 2 จุด) และ overlap filter 4x4, 4, 2x2, 2 จุด ใน i64 |
| `jxr/bits.rs` | อ่านบิตและตาราง VLC ทุกตาราง (ทดสอบว่าเป็น prefix code ครบ) |
