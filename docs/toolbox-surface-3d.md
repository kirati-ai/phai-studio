# ข้อเสนอ: tab "Surface และ 3D" ใน Toolbox

เจ้านาย (2026-12-16): "toolbox มันควรจะมีอีก tab ละ จะเป็นพวก surface และ 3d" ไฟล์นี้เป็นข้อเสนอให้เจ้านายแก้ เมื่อตกลงแล้ว
ให้ย้ายข้อตัดสินไปไว้ใน docs/decisions.md และย้ายแบบไปไว้ใน blueprint

## ตอนนี้เป็นอย่างไร

- Toolbox มี 8 กลุ่ม (All controls, Common controls, Containers, Menus and toolbars, Data, Components, Printing, Dialogs)
  ครบทั้ง 42 ชนิดใน `Kind::ALL` แต่ทุกตัวเป็น control ของฟอร์ม Windows
- ฟอร์มของ Phai OS (`platform = "phai"`) วาดด้วย phai-surface ซึ่งมีของที่ฟอร์ม Windows ไม่มี แต่ของเหล่านี้ลากจาก Toolbox
  ไม่ได้ ต้องเขียนเองใน `.phf`:
  - ส่วนที่เป็น **class ของ control ที่มีอยู่แล้ว** (`phai_form::surface::classes_for`): Panel เป็น ribbon, backstage, dock, launcher,
    menubar, document, card, chips, ruler ...; Button เป็น primary, nav ...; Checkbox เป็น switch; Combo เป็น segmented; Picture เป็น tile
    ทุกวันนี้ต้องวาง Panel ก่อนแล้วค่อยเลือก Class เอง จึงไม่มีใครรู้ว่ามีของพวกนี้
  - หน้า Backstage (`[[sheet]]`) ที่มีชิ้นส่วน 7 ชนิด และหน้าต่างตั้งค่า (`[[dialog]]`) ที่มีชิ้นส่วน 11 ชนิด
- 3D ยังไม่มีเลย มีแค่แผน `viewer3d` ใน docs/viewer3d-plan.md (ใช้ wgpu ซึ่งต้องดาวน์โหลด จึงต้องได้รับอนุญาตก่อน)

## ข้อเสนอ

1. **เพิ่มกลุ่มที่ 9 ชื่อ "Surface and 3D"** ต่อจาก Dialogs ข้างในเป็น **ของสำเร็จรูป ไม่ใช่ control ชนิดใหม่**:
   แต่ละรายการคือ control ที่มีอยู่แล้วพร้อม Class ของมัน (Ribbon = Panel class `ribbon`, Dock = Panel class `dock`, Switch = Checkbox
   class `switch`, Segmented = Combo class `segmented` ...) เมื่อลากไปวางจะได้ control ตัวนั้นที่ตั้ง Class ไว้ให้แล้ว
   ไม่มี control ที่หน้าตาซ้ำกับของเดิม และไม่มี property ใหม่ เป็นไปตามกฎข้อ 5 และข้อ 6 ส่วนนี้ใส่ Backstage และหน้าต่างตั้งค่าด้วย
   ซึ่งเมื่อวางจะเพิ่ม `[[sheet]]` หรือ `[[dialog]]` ลงในฟอร์ม แล้วเปิดตัวแก้ของส่วนนั้น
   **3D:** Viewer3D แสดงไว้ในรายการแต่ยังกดไม่ได้ (เขียนว่า "เร็ว ๆ นี้") จนกว่าจะเริ่มงาน viewer3d
2. **กลุ่มนี้แสดงเฉพาะในฟอร์มของ Phai OS:** ในฟอร์ม Windows กลุ่มนี้จะซ่อนไว้ ไม่ใช่โชว์แบบกดไม่ได้ เพราะ phai-ui บน Windows ยังวาดของเหล่านี้ไม่ได้
   เมื่อ phai-ui วาด Ribbon บน Windows ได้แล้ว (ตามที่ HANDOFF เขียนไว้ว่าเป็นงานต่อไป) ค่อยย้าย Ribbon ไปไว้ในกลุ่ม Menus and toolbars ของทุกฟอร์ม
3. **ส่วนที่ phai-surface วาดได้แต่ยังไม่เป็นชนิดหรือ class ในฟอร์ม** (treemap, ตาราง sheet, taskpane) ไม่ใส่ในรอบนี้ แต่ละตัวต้องเป็น `Kind` ก่อน มี property และ method เหมือนกันทุกที่
   (กฎข้อ 6) และมีหน้า help การใส่ทีละตัวเป็นงานแยกกัน
4. **ไอคอน:** ใช้ไอคอนสีของ Studio ที่ใบไผ่ใช้บน Ribbon อยู่แล้ว ไม่วาดใหม่

## เสร็จเมื่อ

- ในฟอร์มของ Phai OS กลุ่ม "Surface and 3D" อยู่ใน Toolbox เมื่อลากของสำเร็จรูปตัวใดไปวาง ต้องได้ control ที่ตั้ง Class ไว้แล้ว และเมื่อลาก Backstage หรือหน้าต่างตั้งค่า ส่วนนั้นต้องถูกเพิ่มลงใน `.phf`
  เมื่อบันทึกแล้วเปิดใหม่ต้องได้เหมือนเดิม และ `phai-studio --gen` ต้องเขียน `_ui.rs` ที่ build ผ่าน
- ในฟอร์ม Windows กลุ่มนี้ไม่แสดง
- มี test ของ `group_of` และของการเพิ่มแต่ละส่วนลงในฟอร์ม ช่องค้นหาของ Toolbox หาของในกลุ่มนี้เจอ และมีหน้า help ภาษาไทยครบทุกตัว

## ข้อที่ต้องรอเจ้านาย

- ชื่อของกลุ่ม: ใช้ "Surface and 3D" เพราะชื่อกลุ่มอื่นเป็นภาษาอังกฤษตามที่เจ้านายสั่งไว้
- Viewer3D: จะแสดงไว้ก่อนในแบบกดไม่ได้ หรือรอให้มีของจริงก่อนจึงแสดง
- ระหว่างที่ blueprint ใหม่ยังไม่ออก ข้อ 1 และ 2 ถือว่าเป็นการขยาย Toolbox ที่มีอยู่ เพราะไม่มี control ใหม่ ส่วน Viewer3D เป็นส่วนใหม่ ต้องรอ blueprint
