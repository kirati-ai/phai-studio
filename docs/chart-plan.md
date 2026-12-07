# Chart: ตั้งได้ทุกอย่างใน Properties (ร่างให้เจ้านายแก้ 2026-12-06)

เจ้านายสั่ง (2026-12-06 ค่ำ): "chart ควรจะมี properties ให้ครบ ในแต่ละ chart ปรับได้ทุกอย่างใน properties",
"ตอนรันไทม์ต้องมี zoom หรือ export", "ต้องไปเจาะลึกว่าแต่ละ chart มีกำหนดอะไรบ้าง แบบ advance"

หลักที่ใช้ทั้งเอกสาร:
- ยังเป็น control **Chart ตัวเดิม** ไม่สร้างตัวใหม่ แต่ละชนิดกราฟคือค่าหนึ่งของ ChartType
- ทุกอย่างตั้งได้ใน **Properties** และเรียกจากโค้ดด้วยชื่อเดียวกัน ทั้งบน Windows และเว็บ
- ค่าที่เป็น**หน้าตาล้วน ๆ** (สี ความหนาเส้น ขนาดจุด ฟอนต์) ก็อยู่ใน Properties แต่ Studio เขียนลงในชั้น CSS ของ control เอง
  (แบบเดียวกับ BackColor) ธีมของโปรเจกต์จึงยังเปลี่ยนหน้าตาของทุกกราฟได้ทีเดียว ทั้งสองข้อของเจ้านายจึงเป็นจริงพร้อมกัน
- ค่าที่เว้นว่างแปลว่า "ให้กราฟเลือกเอง" แบบที่เป็นอยู่ ฟอร์มเดิมทุกฟอร์มจึงหน้าตาไม่เปลี่ยน

**ทำแล้ว (2026-12-06, f7a44b7 176a0f6 8658c21 และ commit เหตุการณ์):** ทั้งห้าขั้นในลำดับท้ายเอกสาร - ทั้งกราฟ แกน X/Y/Y2
แต่ละชุดข้อมูล (series_props และ Edit Series...) ชนิด advance เส้นอ้างอิง ชนิดใหม่ scatter gauge radar heatmap ตอนรัน
(zoom pan crosshair เมนู PNG/SVG/CSV คัดลอก พิมพ์ follow) และเหตุการณ์ point_clicked zoom_changed series_toggled
บน Windows เว็บ และ designer พร้อมคู่มือ (ctl-chart.html) และตัวอย่าง chart_more

**ทำแล้วอีกแปดข้อ (2026-12-07, "กราฟ ยังไม่ได้ทำ 8 ข้อ << ทำเลย"):** ตามหลัก "หน้าตาคือ CSS" แต่ละข้อเลือกดังนี้
- **CSS** (ธีมตั้งได้ทุกกราฟ `chart { }` หรือทีละกราฟใน Properties เป็น `#id { }`): Padding (`padding` ใหม่ใน phai-theme
  และ Properties) · BorderColor / Border width / มุมมน (`border-color` `border-width` `border-radius` ที่ทุก control มีอยู่แล้ว)
  · ฟอนต์ของกราฟ (`font-family` `font-size` `font-weight` ชื่อกราฟเป็นตัวหนาของฟอนต์เดียวกัน: ไม่มี TitleFont แยก) ·
  Animation = `transition` ที่มีอยู่แล้ว (กราฟโตจากศูนย์ในเวลานั้น ตอนขึ้นจอและตอนได้ตารางหรือชนิดใหม่ ไม่โตตอน add_point
  ไม่โตเมื่อระบบขอให้ลดการเคลื่อนไหว และไม่โตใน designer) จึงไม่มี property "Animation" แยก ปิดได้ด้วย `transition: none`
- **property ของกราฟ** (เปลี่ยนสิ่งที่วาด): LegendAlign · LegendColumns · TooltipFormat · ChartType `bubble`
  (คอลัมน์ถัดจากแต่ละชุดคือขนาดวง)
- ธีมมาตรฐาน phai:light (และ phai:dark) ตั้ง `chart { transition: 400ms ease-out }` (เจ้านาย 2026-12-07: "ใส่ transition ใน phai:light เลย")
  ทุกกราฟของธีมที่ import phai:light จึงโตตอนเปิด ปิดได้ด้วย `transition: none`

แบ่งเป็น 7 ชั้น จากทั้งกราฟลงไปถึงแต่ละจุด ✔ = มีแล้ว

## 1. ทั้งกราฟ (Chart)

| Property | ทำอะไร |
|---|---|
| ChartType ✔ | ชนิดกราฟ (ชุดที่ไม่ได้ตั้งของตัวเองใช้ค่านี้) |
| Text ✔ / TitleAlign / Subtitle | ชื่อกราฟ ชิดซ้าย/กลาง/ขวา ชื่อรองบรรทัดที่สอง |
| Palette | ชุดสี: `theme` (accent ของธีม) `bright` `pastel` `earth` `gray` หรือรายการสี `#12855f, #3b82f6...` |
| BackColor ✔ / PlotBackColor / BorderColor | พื้นทั้งกราฟ พื้นในกรอบที่วาด ขอบ (เขียนลง CSS ของ control) |
| Padding ✔ | ระยะขอบใน (CSS `padding`) |
| Font ✔ / TitleFont | ฟอนต์ตัวเลขและชื่อ (CSS; ชื่อเป็นตัวหนาของฟอนต์เดียวกัน) |
| EmptyText | ข้อความตอนยังไม่มีข้อมูล ("No data yet") |
| Animation ✔ | ค่อย ๆ ขึ้นตอนเปิดและตอนข้อมูลเปลี่ยน (CSS `transition`; ปิดได้) |

## 2. แกน (X, Y และ Y ที่สองทางขวา)

แต่ละแกนมีชุดเดียวกัน ขึ้นต้นด้วย `X` `Y` หรือ `Y2` เช่น YMin XTitle Y2Visible

| Property | ทำอะไร |
|---|---|
| Min / Max / Step | ช่วงและระยะของแกน (มีแล้วสำหรับแกนค่า: ValueMin ValueMax ValueStep ✔ จะกลายเป็น YMin YMax YStep โดยชื่อเดิมยังอ่านได้) |
| MinorStep | ขีดย่อยระหว่างตัวเลข |
| Title | ชื่อแกน เช่น "นอต" "องศา" (แกน Y เขียนตั้ง) |
| Format | รูปแบบตัวเลข: `0.0` `#,##0` `0%` `฿#,##0` หรือเวลา `HH:mm` `dd/MM` |
| Labels | ข้อความแทนตัวเลข: `0=N, 90=E, 180=S, 270=W` (แกนทิศเขียนเป็นตัวอักษร) |
| Reversed | กลับด้าน (ค่ามากอยู่ล่าง เช่นความลึก) |
| Logarithmic | สเกลลอการิทึม |
| Wrap ✔ | ค่าวนรอบ (ทิศ 360) |
| Grid / MinorGrid | เส้นตาราง มี/ไม่มี ทึบ/ประ |
| Visible | แสดงแกนหรือไม่ |
| Crossing | แกนตัดกันที่ค่าเท่าไร (เช่น 0 ตรงกลาง) |
| LabelAngle | หมุนตัวหนังสือบนแกน X (0, 45, 90) เมื่อชื่อยาว |
| TimeStep | แกนเวลา: ป้ายทุกกี่นาที (เว้นว่าง = ตามที่ว่าง แบบที่ทำแล้ว ✔) |

## 3. ชุดข้อมูล (Series) — ตั้งทีละชุด

ในตัวออกแบบเป็นหน้าต่าง **"ชุดข้อมูล..."** ในเมนูลัด (smart tag) แบบ Columns ของ Data grid เก็บใน `.phf` เป็น
`[[control.series_props]]` ตามลำดับชุด (เหมือน `column_props` ของ grid)

| Property | ทำอะไร |
|---|---|
| Type | ชนิดของชุดนี้ (ผสมได้: แท่งยอดขาย + เส้นกำไร) |
| Color | สีของชุด |
| LineWidth / LineStyle | ความหนาเส้น · ทึบ ประ จุด |
| Smooth | เส้นโค้งนุ่มแทนเส้นหักมุม (ความตึงตั้งได้) |
| Step | เส้นขั้นบันได (ค่าที่เปลี่ยนเป็นขั้น เช่น สถานะเครื่อง) |
| Marker / MarkerSize | รูปจุดของชุดนี้ (วงกลม สามเหลี่ยม สี่เหลี่ยม ข้าวหลามตัด กากบาท ไม่มี) · ขนาด (Markers ✔ ตอนนี้ตั้งทั้งกราฟ) |
| Fill / FillOpacity | ระบายใต้เส้น ความทึบ ไล่สี |
| Axis | ใช้แกน Y หรือ Y2 (ความเร็วนอตทางซ้าย อุณหภูมิทางขวา) |
| ShowValues / ValueFormat / ValuePosition | ตัวเลขบนแท่งหรือจุด รูปแบบ อยู่ใน/บน/ล่าง |
| Visible | ซ่อนชุด (คลิกที่คำอธิบายก็ซ่อน/แสดงได้ตอนรัน) |
| LegendText | ชื่อในคำอธิบาย (ถ้าไม่ใช่ชื่อหัวคอลัมน์) |
| Empty | จุดที่ไม่มีค่า: เว้นช่อง ลากข้าม หรือถือเป็นศูนย์ |
| Trend | เส้นแนวโน้มของชุดนี้: เส้นตรง ค่าเฉลี่ยเคลื่อนที่ N จุด |

## 4. แต่ละชนิดกราฟ (advance)

| ชนิด | ค่าของชนิดนี้ |
|---|---|
| column / bar | Stacked (ซ้อน) · Stacked100 (ซ้อนเป็นร้อยละ) · BarWidth (ความกว้างแท่ง 0.1-1) · Gap ระหว่างชุด · Corner (มุมมน) · ค่าติดลบสีอื่น · Range (แท่งจากค่าต่ำถึงสูง) |
| line | Smooth · Step · Marker · Fill ใต้เส้น (ก็คือ area) · ScatterX (แกน X เป็นตัวเลข/เวลาจริง ระยะไม่เท่า) |
| area | Stacked · Stacked100 · FillOpacity · Range (แถบระหว่างค่าต่ำกับสูง เช่น ต่ำสุด-สูงสุดของวัน) |
| pie / doughnut | StartAngle · Clockwise · HoleSize (โดนัท) · Explode (ดึงชิ้นออก) · LabelStyle (ใน/นอก/มีเส้นโยง/ไม่มี) · LabelFormat (ชื่อ ค่า ร้อยละ) · OthersBelow (ชิ้นเล็กกว่า x% รวมเป็น "อื่น ๆ") · CenterText (ข้อความกลางโดนัท) |
| candlestick | UpColor / DownColor · Hollow (แท่งกลวงเมื่อขึ้น) · OHLC (แบบขีด) · Volume (แท่งปริมาณด้านล่าง) |
| compass ✔ | Sectors ✔ · Ticks (ขีดทุกกี่องศา) · Digits (ตัวเลขกลางกี่หลัก) · NeedleStyle · หน่วยใต้ตัวเลข |
| windrose ✔ | SpeedBins ✔ · Calm ✔ · Directions ✔ · RingStep (วงร้อยละทุกกี่ %) · Colors ของแต่ละช่วงความเร็ว |
| windsock ✔ | Heading ✔ · FullSpeed (ความเร็วที่ถุงลมเต็ม: 10 นอต) · สีลานจอด |
| ใหม่: scatter | จุดกระจาย X-Y (สองค่าต่อจุด) · ขนาดจุดจากค่าที่สาม (bubble ✔) |
| ใหม่: radar | ใยแมงมุม เปรียบเทียบหลายด้าน |
| ใหม่: gauge | หน้าปัดเข็มเดียวพร้อมช่วงสี เขียว/เหลือง/แดง (ความเร็วลม อุณหภูมิ) |
| ใหม่: heatmap | ตารางสี (ชั่วโมง × วัน) |

ชนิดใหม่ทั้งสี่ยังเป็นค่าของ ChartType ของ control เดิม

## 5. เส้นอ้างอิงและแถบ (ReferenceLines)

เส้นหรือแถบที่ค่าคงที่ เช่น **ลมเกิน 30 นอตห้ามบิน** หรือช่วงอุณหภูมิปกติ: `"30 red ห้ามบิน; 20-30 #fde68a เฝ้าระวัง"`
ตั้งได้ทั้งแกน X (ช่วงเวลา กะงาน) และ Y · ค่าที่เกินเส้นเปลี่ยนสีได้ (`AlertColor`)

## 6. คำอธิบาย (Legend)

Legend ✔ · LegendDocking ✔ · LegendAlign ✔ (ต้น/กลาง/ท้าย) · LegendTitle · LegendColumns ✔ (กี่คอลัมน์) ·
LegendValues (ค่าล่าสุดของแต่ละชุดต่อท้ายชื่อ เช่น "Wind 1  8.6 kn") · คลิกเพื่อซ่อน/แสดงชุด

## 7. ตอนรัน: zoom, export, เครื่องมือ

| Property | ทำอะไร |
|---|---|
| Zoom | `none` `x` `y` `xy`: ลากเลือกช่วงเพื่อขยาย ล้อเมาส์ซูม คลิกขวา/ดับเบิลคลิกกลับเต็ม (นิ้วบนจอสัมผัสและเว็บก็ทำได้) |
| Pan | ลากเลื่อนเมื่อขยายอยู่ |
| Crosshair | เส้นกากบาทตามเมาส์ พร้อมค่าบนแกน |
| Tooltip ✔ / TooltipFormat ✔ | กล่องค่าตามเมาส์ (มีแล้ว) รูปแบบข้อความ |
| ContextMenu | คลิกขวามีเมนู: คัดลอกภาพ · บันทึกเป็น PNG / SVG · บันทึกข้อมูลเป็น CSV · พิมพ์ · กลับเต็ม |
| Follow | ข้อมูลสด: เลื่อนตามจุดล่าสุด หยุดเลื่อนเมื่อผู้ใช้ซูมดูย้อนหลัง |

เมธอดในโค้ด: `zoom(x0, x1)` `reset_zoom()` `export_png(path)` `export_svg(path)` `export_csv(path)` `copy()` `print()`
เหตุการณ์: `point_clicked(series, index)` `zoom_changed` `series_toggled`

## ลำดับที่เสนอ

1. **ตอนรัน**: Zoom, Pan, Crosshair, เมนูคลิกขวา, export PNG/SVG/CSV, คัดลอก, พิมพ์ (เจ้านายยกตัวอย่างข้อนี้)
2. **ชุดข้อมูลทีละชุด**: หน้าต่าง "ชุดข้อมูล..." ใน Studio, `series_props` ใน .phf, Color, LineWidth, LineStyle, Marker,
   Smooth, Step, Axis (Y2), ShowValues
3. **แกน**: X/Y/Y2 ครบ (Title, Format, Labels N/E/S/W, Reversed, Logarithmic, Grid, LabelAngle)
4. **ชนิดกราฟ advance**: stacked, pie labels/explode/others, candlestick colors และ volume, เส้นอ้างอิงและแถบ, LegendValues
5. **ชนิดใหม่**: scatter/bubble, gauge, radar, heatmap

แต่ละขั้นมีเทสต์ คำอธิบายไทยใน Properties หน้าคู่มือ และตัวอย่าง ทำเหมือนกันบน Windows และเว็บ
