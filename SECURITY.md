# ความปลอดภัย · Security

## แจ้งช่องโหว่ / Reporting a vulnerability

**อย่าเปิด issue สาธารณะ** ใช้ปุ่ม **Report a vulnerability** ในแท็บ Security ของ repository นี้
(GitHub private vulnerability reporting) เรื่องจะเห็นแค่ผู้ดูแลจนกว่าตัวแก้จะออก

**Do not open a public issue.** Use **Report a vulnerability** in this repository's Security tab
(GitHub private vulnerability reporting): only the maintainers see it until a fix is out.

บอกเรามาด้วย / Please include:
- รุ่นของ Phai Studio (Help > About) และ Windows รุ่นไหน / the Phai Studio version (Help > About) and Windows version
- วิธีทำให้เกิดที่สั้นที่สุด / the shortest way to show it (ไฟล์ .phf, .phj หรือโปรเจกต์ที่สั้นที่สุด / the smallest .phf, .phj or project)
- ผลที่เกิด / what it lets an attacker do (รันโค้ดเมื่อเปิดไฟล์ อ่านหรือเขียนไฟล์นอกโปรเจกต์ ตัวติดตั้งหรือตัวอัปเดตถูกปลอม ... / code run on opening a file, files read or written outside the project, a forged installer or update ...)

## สิ่งที่เราสัญญา / What we promise (ร่าง รอเจ้านายยืนยัน · draft)

| | |
|---|---|
| ตอบรับว่าได้เรื่องแล้ว / first answer | ภายใน 3 วัน / within 3 days |
| บอกว่ารับเป็นช่องโหว่หรือไม่ / confirmed or not | ภายใน 7 วัน / within 7 days |
| ตัวแก้สำหรับเรื่องร้ายแรง / a fix for a critical one | ภายใน 14 วัน / within 14 days |
| ตัวแก้สำหรับเรื่องอื่น / a fix for the others | ในรุ่นถัดไป / in the next release |

ตัวแก้ เทสต์ที่โจมตีช่องนั้น และรุ่นใหม่ ออกพร้อมกัน ผู้แจ้งได้ชื่อในบันทึกรุ่น ถ้าต้องการ

The fix, a test that attacks the hole, and a new release come out together. Reporters are thanked
in the release notes if they wish.

## รุ่นที่ได้รับการแก้ / Supported versions

แก้เฉพาะรุ่นล่าสุด / Only the latest release gets fixes.

## สิ่งที่ทำอยู่แล้ว / What is already done

ตัวอัปเดต (phai-update) ติดตั้งเฉพาะรุ่นที่ลายเซ็นของผู้ทำถูกต้อง ไลบรารีที่เข้าไปในโปรแกรมของคุณ (phai-ui, phai-form, phai-data...) อยู่ภายใต้ใบอนุญาตไผ่ 1.1 ไปกับโปรแกรมของคุณได้ และถูกตรวจด้วยเทสต์ของมันเอง

The updater (phai-update) installs only a release whose maker's signature checks out. The libraries that go into your programs (phai-ui, phai-form, phai-data...) are under the Phai License 1.1, free to go with your program, and checked by their own tests.
