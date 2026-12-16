# phai-studio.monrak.net: แปลงจาก PHP / converted from PHP

เขียนโดย `phs convert` (Phai Studio's docs/phs_blueprint.md พ4 ก3). หน้าจอ (view) 0 ไฟล์และ layout 0 ไฟล์:
เขียนเป็น `.phs` แล้ว 0 ไฟล์, ยังไม่ได้เขียน 0 ไฟล์ (ด้านล่างบอกเหตุพร้อม code)

## จุดนี้ต้องดู / to look at (0)

หน้าเขียนแล้ว แต่ตรงนี้ส่งค่าออกเหมือน PHP ทุกตัวอักษรโดยไม่รู้ว่าปลอดภัยไหม หรือยังแปลงไม่ได้ (ถึงตรงนั้นหน้าตอบ 500 บอกบรรทัด)


## ยังไม่ได้เขียน / not written yet (0)

ทำงานเอง (ตั้งค่าซ้ำ, ลูปที่นับ...) ซึ่ง `.phs` ไม่มี: ส่วนนั้นจะย้ายไปเป็นฟังก์ชันใน `.rs` ของ part


## ทางเข้าของเว็บ / the site's front controller

ทุกที่อยู่ (ยกเว้นไฟล์ใน `public/`) ไปที่ `public/index.php` ของเว็บ ทำงานแบบที่ PHP ทำ (`pages/[...path].rs`: `$_SERVER`, `$_GET`, `$_POST`, session, header, cookie) เว็บตรวจ CSRF ของมันเอง; PDO ไปที่ไฟล์ Phai SQL ของเว็บ (`data/site.phdb`, หรือ `PHS_DB`) ผ่าน MySQL ของ phai-sql ในโปรแกรมเดียวกัน: ค่า DSN รหัสผ่านใน PHP ไม่ใช้ / PDO goes to the site's Phai SQL file through phai-sql's MySQL, in the same program; the DSN and password in the PHP are not used

## code ของเว็บ / the site's code (ก4)

เขียนเป็น Rust ใน `src/code/` แล้ว 2 ไฟล์: class 0 ตัว, method 0 ตัว, ฟังก์ชัน 12 ตัว

### จุดนี้ต้องดู / to look at (0)

เขียนแล้วแต่ไม่เหมือน PHP ทุกอย่าง หรือยังแปลงไม่ได้ (ถึงตรงนั้นเกิด exception บอกไฟล์และบรรทัด)


## ชื่อของเว็บที่หน้าเรียก / the site's own names the pages call (0)

อยู่ใน `src/app.rs`: แต่ละชื่อไปที่ code ของเว็บ (`src/code/`)


---
แปลงเมื่อ 16/12/2569 21:55 ใช้เวลาอ่านและแปลง 0.2 วินาที / converted 16/12/2569 21:55 in 0.2 s
