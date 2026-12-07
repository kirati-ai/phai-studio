# Toolbox page: Chart (see control_pages.py for the fields).
PAGES = {
    'chart': dict(
        title='กราฟ', winforms='Chart',
        intro='''<p>วาด<b>ตัวเลขเป็นภาพ</b> ให้เห็นทันทีว่าอะไรมาก อะไรน้อย ขึ้นหรือลง เช่น ยอดขายรายเดือน ส่วนแบ่งลูกค้า ราคาที่ขยับอยู่ตลอด
เส้นและวงกลมเรียบ สีตามธีมของโปรเจกต์ทั้งแบบสว่างและมืด เอาเมาส์ไปชี้แล้วจะมีกล่องบอกค่า</p>
<ul><li><b>ข้อมูล</b> เป็นตาราง: บรรทัดละแถว คั่นด้วยจุลภาค <b>บรรทัดแรกเป็นหัวคอลัมน์</b> - คอลัมน์แรกคือชื่อหมวด (เดือน วัน)
คอลัมน์ต่อไปคือข้อมูลแต่ละชุด (ยอดขาย ต้นทุน) เช่น<br><code>Month, Sales, Cost</code><br><code>Jan, 120, 80</code><br>
แก้ได้ในตัวออกแบบจากเมนูลัด (smart tag) <b>แก้ข้อมูล...</b> หรือในโค้ดด้วย <code>set_data_text</code></li>
<li><b>ChartType</b>: <code>column</code> แท่งตั้ง · <code>bar</code> แท่งนอน · <code>line</code> เส้น · <code>area</code> พื้นที่ ·
<code>pie</code> วงกลม · <code>doughnut</code> โดนัท · <code>candlestick</code> แท่งเทียน (คอลัมน์ เปิด สูง ต่ำ ปิด) ·
<code>scatter</code> จุดกระจาย · <code>bubble</code> วงตามขนาด · <code>gauge</code> หน้าปัด · <code>radar</code> ใยแมงมุม · <code>heatmap</code> ตารางสี (ด้านล่าง)</li>
<li>วงกลมและโดนัทวาด<b>ชุดแรกชุดเดียว</b> ชิ้นละหมวด</li>
<li><b>ข้อมูลสด</b>: <code>add_point</code> เพิ่มทีละจุด ตั้ง <b>MaxPoints</b> ให้เก็บแค่จุดล่าสุดกี่จุด จุดเก่าหายไปเอง - เหมาะกับราคาหรือค่าจากเครื่องวัด</li>
<li><b>Legend</b> = False ซ่อนชื่อและสีของแต่ละชุด</li>
<li>ชนิดแต่ละชุดต่างกันได้ (แท่งกับเส้น) และชุดหนึ่งอยู่แกนขวาได้ - <b>แก้ชุดข้อมูล...</b> ใน smart tag</li>
<li><b>ชื่อชุดข้อมูล</b>ในแถวแรกผ่านคำแปลของโปรแกรม<b>ทีละชื่อ</b> ("Wind 1" แปลครั้งเดียวใช้ได้ทุกกราฟ) และอยู่ในตารางคำแปลของโปรเจกต์ เทสต์คำแปลจึงจับได้เมื่อลืม</li></ul>
<h3>กราฟลม: หน้าปัดเข็มทิศ wind rose และถุงลม</h3>
<p>เพิ่มเมื่อ 2026-12-06 สำหรับหน้าจอลมของลานจอดเฮลิคอปเตอร์ - ยังเป็น control <b>กราฟ</b> ตัวเดิม แค่เลือก <b>ChartType</b>:</p>
<ul><li><code>compass</code> หน้าปัด 0-360 เหนืออยู่บน หมุนตามเข็มนาฬิกา <b>เข็มละชุดข้อมูลจากแถวสุดท้าย</b> (ขณะนั้น เฉลี่ย 2 นาที เฉลี่ย 10 นาที)
ชุดที่ไม่มีค่าไม่มีเข็ม กลางวงเป็นทิศของเข็มแรกสามหลัก <code>007°</code> ใต้ลงมาเป็นชื่อของแถวสุดท้าย - โปรแกรมใส่ความเร็วตรงนั้น:
<code>ui.dial.add_point("5.31 kn", &amp;[7.0, 15.0])</code> · <b>Sectors</b> = <code>120-200</code> แรเงาช่วงทิศ (เช่นทิศที่ห้ามลงจอด)</li>
<li><code>windrose</code> แต่ละแถวคือการวัดหนึ่งครั้ง <code>เวลา, ทิศ, ความเร็ว</code> (ตั้ง MaxPoints เป็นช่วงเวลาที่นับ) แต่ละช่องทิศซ้อนสีตามความเร็ว
ยาวตามร้อยละของเวลา ลมสงบอยู่กลาง · <b>SpeedBins</b> = <code>5, 10, 20</code> หรือ <code>beaufort</code> (มาตราโบฟอร์ตเป็นนอต) · <b>Calm</b> ความเร็วที่ถือว่าลมสงบ ·
<b>Directions</b> 16 หรือ 36 ช่อง (ช่องเหนืออยู่กลาง 0° ทิศ 359 กับ 001 จึงอยู่ช่องเดียวกัน)</li>
<li><code>windsock</code> ลานจอดมองจากด้านบน ถุงลมชี้ไปทางที่ลมพัดไป ยาวขึ้นเมื่อลมแรง (ทิศและความเร็วของแถวสุดท้าย) · <b>Heading</b> หมุนตัว H ตามทิศหัวของแท่น</li>
<li>ตัวอักษรทิศ (N E S W) และ "Calm" ผ่านคำแปลของโปรแกรม: ใส่ <code>เหนือ</code> <code>ออก</code> <code>ใต้</code> <code>ตก</code> <code>ลมสงบ</code> ในตารางคำแปลได้</li></ul>
<figure><img class="shot" src="img/ctl-chart-compass.png" alt="หน้าปัดเข็มทิศ" width="300"> <img class="shot" src="img/ctl-chart-windsock.png" alt="ถุงลมบนลานจอด" width="290">
<figcaption>compass (แรเงา 120-200) และ windsock ในหน้าออกแบบ</figcaption></figure>
<figure><img class="shot" src="img/ctl-chart-windrose.png" alt="wind rose" width="420"><figcaption>windrose แบบโบฟอร์ต</figcaption></figure>
<h3>กราฟย้อนหลังตามเวลา: แกนตายตัว ค่าที่วนรอบ จุดแต่ละแบบ</h3>
<p>เพิ่มเมื่อ 2026-12-06 สำหรับกราฟเส้นที่เก็บค่าจากเครื่องวัดย้อนหลังหลายชั่วโมง (ทิศและความเร็วลม อุณหภูมิ แรงดัน):</p>
<ul><li><b>YMin</b> · <b>YMax</b> · <b>YStep</b> (หมวด แกน Y) แกนค่าตายตัว เช่น ความเร็ว 0 ถึง 20 ทีละ 2 - กราฟไม่ขยับตามข้อมูล
เทียบด้วยตาได้ตลอด ค่าที่เกินแกนวาดชิดขอบ · เว้นว่าง = ตามข้อมูลเหมือนเดิม</li>
<li><b>Wrap</b> = <code>360</code> ค่าที่วนรอบอย่างทิศลม: เส้นที่ข้ามทิศเหนือ (350 ไป 10) ออกขอบหนึ่งแล้วกลับเข้าอีกขอบ
<b>ไม่ลากเป็นยอดแหลมทั่วกราฟ</b> · ตั้ง <b>YMin</b> = <code>-180</code> ให้ทิศเหนืออยู่กลางกราฟ (ตัวเลขแกนวนตาม: 180 270 0 90 180)
ลมที่พัดแถวทิศเหนือจึงเป็นเส้นต่อเนื่อง</li>
<li><b>Markers</b> = True ทุกจุดมีเครื่องหมาย แต่ละชุดคนละรูป (วงกลม สามเหลี่ยม สี่เหลี่ยม สามเหลี่ยมคว่ำ ข้าวหลามตัด)
จุดและเส้นเล็กลงเองเมื่อจุดถี่</li>
<li><b>LegendDocking</b> = <code>right</code> คำอธิบายชุดข้อมูลเป็นแนวตั้งด้านขวา (หรือ <code>bottom</code> ด้านล่าง)</li>
<li>ชื่อหมวดที่เป็น<b>เวลา</b> (<code>11:05</code>, <code>11:05:30</code>, <code>2026-12-06 11:05</code>) แสดงที่เวลาลงตัว
ทุก 1 5 15 นาที หรือทุกชั่วโมง ตามที่ที่มี พร้อมขีดบนแกน ข้ามเที่ยงคืนได้</li></ul>
<figure><img class="shot" src="img/ctl-chart_history.png" alt="กราฟทิศและความเร็วลมย้อนหลังสองชั่วโมง" width="760">
<figcaption>ทิศลม (Wrap 360, YMin -180, YStep 45, YLabels เป็น N NE E...) และความเร็วลม (0 ถึง 20 ทีละ 2, YTitle เขียนตั้งขึ้น,
ReferenceLines เส้นประที่ 15 นอต) ย้อนหลัง 120 นาที Markers และ LegendDocking = right - ตัวอย่าง <code>chart_history</code></figcaption></figure>
<h3>ปรับได้ทุกอย่างใน Properties</h3>
<p>ทุกค่าของกราฟอยู่ในหน้าต่าง Properties แยกเป็นหมวด และตั้งในโค้ดได้ด้วยชื่อเดียวกัน <code>ui.speed.set("y_max", "30")</code> ทั้งบน Windows และเว็บ:</p>
<ul><li><b>ทั้งกราฟ</b>: Subtitle บรรทัดที่สอง · TitleAlign · Palette (<code>bright</code> <code>pastel</code> <code>earth</code> <code>gray</code> หรือรายการสี) ·
PlotBackColor · EmptyText ข้อความตอนยังไม่มีข้อมูล · TooltipFormat รูปแบบตัวเลขในกล่องค่าตามเมาส์ (<code>0.0 kg</code>)</li>
<li><b>หน้าตาของกล่องกราฟ</b> เป็น CSS เหมือน control อื่น: ตั้งในธีมทีเดียวทุกกราฟ (<code>chart { ... }</code>) หรือทีละกราฟใน Properties -
<b>Padding</b> ระยะขอบใน · <b>Border width</b> · <b>BorderColor</b> · มุมมน (เส้นรอบกราฟและมุมโค้ง) · <b>FontFamily</b> · <b>Font</b> · <b>Bold</b>
(ชื่อกราฟเป็นตัวหนาของฟอนต์เดียวกัน) · <b>Transition</b> เช่น <code>400ms ease-out</code> กราฟ<b>ค่อย ๆ โตขึ้นจากศูนย์</b>ตอนเปิดหน้าจอ
และเมื่อได้ข้อมูลหรือชนิดใหม่ (แกนอยู่นิ่ง <code>add_point</code> ไม่โต) ไม่โตเมื่อเครื่องตั้งให้ลดการเคลื่อนไหว และไม่โตในหน้าออกแบบ<br>
<code>chart { padding: 16px; border-width: 1px; border-radius: 8px; transition: 400ms ease-out }</code> - ธีมมาตรฐานตั้ง
<code>chart { transition: 400ms ease-out }</code> ไว้แล้ว ตั้ง <code>transition: none</code> ถ้าอยากให้นิ่ง</li>
<li><b>แกน X แกน Y และแกน Y2 (ขวา)</b> แต่ละแกน: Min Max Step MinorStep · Title ชื่อแกน · Format รูปแบบตัวเลข
(<code>0.0</code> <code>#,##0</code> <code>0%</code> <code>฿#,##0</code> <code>0.0 kn</code> <code>000°</code> <code>HH:mm</code>) · Labels คำแทนตัวเลข
(<code>0=N, 90=E</code>) · Reversed กลับด้าน · Logarithmic · Grid และ MinorGrid (ทึบ ประ จุด) · Crossing · LabelAngle หมุนชื่อที่ยาว</li>
<li><b>คำอธิบาย</b>: Legend · LegendDocking · LegendAlign ชิดต้น กลาง หรือท้าย · LegendColumns แบ่งชื่อเป็นกี่คอลัมน์
(0 = เรียงต่อกันแล้วขึ้นแถวใหม่) · LegendTitle · LegendValues ค่าล่าสุดต่อท้ายชื่อ - ตอนรัน <b>คลิกชื่อเพื่อซ่อนหรือแสดงชุดนั้น</b></li>
<li><b>แท่งและพื้นที่</b>: Stacked (<code>stacked</code> ซ้อน · <code>percent</code> รวม 100%) · BarWidth · BarCorner</li>
<li><b>วงกลมและโดนัท</b>: PieStartAngle · PieClockwise · HoleSize · PieLabels (<code>inside</code> บนชิ้น · <code>outside</code> ข้างชิ้นพร้อมเส้นโยง) ·
PieLabelFormat · Explode ดึงชิ้นออก · OthersBelow รวมชิ้นเล็กเป็น "อื่น ๆ" · CenterText</li>
<li><b>แท่งเทียน</b>: UpColor · DownColor · Hollow · Volume</li>
<li><b>ReferenceLines</b> เส้นและแถบที่ค่าคงที่พร้อมข้อความ คั่นด้วย <code>;</code> เช่น
<code>30 red ห้ามบิน; 20-30 #fde68a เฝ้าระวัง; y2 50; x 11:00-12:00 ประชุม</code></li>
<li><b>แต่ละชุดข้อมูล</b>: smart tag <b>แก้ชุดข้อมูล...</b> ตั้งทีละชุด - ชนิด (กราฟผสม: แท่งกับเส้น) สี ความหนา เส้นประ เส้นโค้ง ขั้นบันได
เครื่องหมาย พื้นใต้เส้น แกน (<code>y2</code> = แกนขวา) ค่าบนจุด ชื่อในคำอธิบาย ช่องว่างในข้อมูล เส้นแนวโน้ม (<code>linear</code>, <code>average 5</code>)
ช่องที่ว่าง = ตามกราฟ ในโค้ด <code>ui.sales.set_series(2, "axis", "y2")</code></li></ul>
<h3>ชนิดอื่น ๆ: จุดกระจาย หน้าปัด ใยแมงมุม ตารางสี</h3>
<ul><li><code>scatter</code> คอลัมน์แรกเป็นตัวเลข จุดอยู่ตามค่าทั้งสองแกน ใส่ <b>trend</b> = <code>linear</code> ที่ชุดข้อมูลเพื่อดูแนวโน้ม</li>
<li><code>bubble</code> จุดกระจายที่วงใหญ่ตามค่า: <b>คอลัมน์ถัดจากแต่ละชุดคือขนาด</b> เช่น <code>น้ำหนัก, ส่วนสูง, อายุ</code> =
ชุดส่วนสูงหนึ่งชุด วงใหญ่ตามอายุ (พื้นที่วงตามค่า) ขนาดอยู่ในกล่องค่าด้วย</li>
<li><code>gauge</code> หน้าปัดของค่าล่าสุดของชุดแรก จาก YMin ถึง YMax แถบสีจาก ReferenceLines (<code>0-15 #86efac ปกติ; 15-25 #fde68a เฝ้าระวัง</code>)</li>
<li><code>radar</code> แกนละหมวด ชุดละรูป เทียบหลายด้านพร้อมกัน</li>
<li><code>heatmap</code> แถวคือหมวด คอลัมน์คือชุด สีเข้มตามค่า ตัวเลขในช่องเมื่อมีที่</li></ul>
<figure><img class="shot" src="img/ctl-chart_more.png" alt="กราฟหกแบบ" width="760">
<figcaption>เส้นบนแกนขวากับแท่ง จุดกระจายกับเส้นแนวโน้ม หน้าปัด ใยแมงมุม ตารางสี และโดนัทที่ชื่ออยู่ข้างชิ้น -
ตั้งใน Properties ทั้งหมด ไม่มีโค้ด (ตัวอย่าง <code>chart_more</code>)</figcaption></figure>
<figure><img class="shot" src="img/ctl-chart_style.png" alt="กราฟวงตามขนาด คำอธิบายสามคอลัมน์ และคำอธิบายด้านขวา" width="760">
<figcaption>bubble (วงใหญ่ตามอายุ TooltipFormat <code>0 cm</code>) ในกล่องที่ CSS ตั้ง (Padding 20, เส้นรอบ มุมมน 10, Transition) ·
LegendColumns 3 กับ LegendAlign center และ FontFamily Tahoma · คำอธิบายด้านขวาอยู่กลางด้าน - ตัวอย่าง <code>chart_style</code></figcaption></figure>
<h3>ตอนรัน: ขยาย เลื่อน ส่งออก</h3>
<ul><li><b>Zoom</b> (<code>x</code>): ลากเลือกช่วงหรือหมุนล้อเมาส์เพื่อขยาย ลากด้วยปุ่มกลางหรือกด Ctrl เพื่อเลื่อน <b>ดับเบิลคลิก</b>หรือ Esc กลับแสดงทั้งหมด ·
<code>y</code> ขยายแกนค่า · <code>xy</code> ทั้งสอง · <code>none</code> ปิด ข้อมูลสดที่เข้ามาระหว่างขยาย ส่วนที่ดูเลื่อนตาม</li>
<li><b>Crosshair</b>: เส้นกากบาทตามเมาส์ พร้อมค่าบนแกน</li>
<li><b>ContextMenu</b> (เปิดอยู่): คลิกขวา - คัดลอกภาพ · คัดลอกข้อมูล (วางใน Excel ได้) · บันทึกเป็น PNG · SVG (คมทุกขนาด) · CSV (Excel อ่านไทยได้) · พิมพ์ · แสดงทั้งหมด</li>
<li>ในโค้ด: <code>zoom_to</code> <code>reset_zoom</code> <code>export_png</code> <code>export_svg</code> <code>export_csv</code> <code>copy</code> <code>print</code> - ตารางด้านล่าง</li>
<li><b>เหตุการณ์</b> (แท็บ Events): <b>PointClicked</b> คลิกจุด แท่ง หรือชิ้น - <code>e.series</code> <code>e.index</code> อ่านค่าด้วย
<code>ui.sales.value(e.index, e.series)</code> <code>label(e.index)</code> <code>series_name(e.series)</code> ·
<b>ZoomChanged</b> ผู้ใช้ขยายหรือกลับทั้งหมด · <b>SeriesToggled</b> คลิกชื่อในคำอธิบาย - เกิดเฉพาะที่ผู้ใช้ทำ ไม่ใช่ที่โค้ดสั่ง</li>
<li>ข้อมูลเป็นแสนจุดก็ลื่น: วาดเท่าที่มีพิกเซล ค่าสูงสุดและต่ำสุดของแต่ละช่วงยังอยู่</li></ul>''',
        examples=[
            ('1. เปลี่ยนชนิดกราฟ', '<p>ข้อมูลยอดขายใส่ไว้ในตัวออกแบบแล้ว (Items) ปุ่มแต่ละปุ่มแค่บอกว่าจะวาดแบบไหน:</p>', ['kinds']),
            ('2. ข้อมูลที่เข้ามาเรื่อย ๆ', '<p><a href="ctl-timer.html">ตัวจับเวลา</a> เพิ่มราคาใหม่ทุกครึ่งวินาที กราฟเส้นตั้ง MaxPoints = 30 ไว้ จึงเลื่อนไปเรื่อย ๆ:</p>', ['live']),
            ('', '<p>หยุดและเริ่มใหม่:</p>', ['startstop']),
        ],
        tries=['เพิ่มปุ่ม "แท่งนอน" ที่ใช้ <code>set_type("bar")</code>',
               'อ่านยอดขายจาก <a href="ctl-grid.html">ตารางข้อมูล</a> แล้วส่งให้กราฟด้วย <code>set_data</code>',
               'ใช้ <code>highlight(Some(4))</code> ชี้เดือนที่ขายดีที่สุดให้เห็นตั้งแต่เปิดหน้าต่าง'],
    ),
}

TH = {
    'Chart.set_data': 'ใส่ข้อมูลเป็นแถว แถวแรกคือหัวคอลัมน์ (ชื่อหมวด แล้วชื่อแต่ละชุด)',
    'Chart.set_data_text': 'ใส่ข้อมูลเป็นข้อความ บรรทัดละแถว คั่นด้วยจุลภาค บรรทัดแรกคือหัวคอลัมน์',
    'Chart.add_point': 'เพิ่มจุดต่อท้าย: ชื่อของจุด (เวลา วัน) กับค่าของแต่ละชุด',
    'Chart.set_max_points': 'เก็บจุดล่าสุดไว้กี่จุด จุดเก่าสุดหายไปก่อน (0 = เก็บทั้งหมด)',
    'Chart.set_type': 'ชนิดกราฟ: <code>"column"</code>, <code>"bar"</code>, <code>"line"</code>, <code>"area"</code>, <code>"pie"</code>, <code>"doughnut"</code>, <code>"candlestick"</code>, <code>"scatter"</code>, <code>"bubble"</code>, <code>"gauge"</code>, <code>"radar"</code>, <code>"heatmap"</code>, <code>"compass"</code>, <code>"windrose"</code>, <code>"windsock"</code>',
    'Chart.set_title': 'ชื่อกราฟด้านบน',
    'Chart.set_legend': 'แสดงชื่อและสีของแต่ละชุดหรือไม่',
    'Chart.highlight': 'ชี้หมวดที่ k เหมือนเอาเมาส์ไปวาง แสดงค่าในกล่อง (<code>None</code> = เลิกชี้)',
    'Chart.clear': 'ลบจุดทั้งหมด หัวคอลัมน์ยังอยู่',
    'Chart.set_axis': 'แกนค่าตายตัว: ต่ำสุด สูงสุด ระยะห่าง (<code>None</code> = ตามข้อมูล) เช่น <code>set_axis(Some(0.0), Some(20.0), Some(2.0))</code>',
    'Chart.set_wrap': 'ค่าที่วนรอบ เช่น <code>Some(360.0)</code> สำหรับทิศ เส้นที่ข้ามทิศเหนือไม่ลากผ่านทั้งกราฟ (<code>None</code> = ไม่วน)',
    'Chart.set_markers': 'ทำเครื่องหมายทุกจุดบนเส้น แต่ละชุดคนละรูป',
    'Chart.set_legend_docking': 'ตำแหน่งคำอธิบาย: <code>"top"</code>, <code>"right"</code> หรือ <code>"bottom"</code>',
    'Chart.set': 'ตั้งค่าใดก็ได้ด้วยชื่อเดียวกับใน Properties ค่าเป็นข้อความ เช่น <code>ui.speed.set("reference_lines", "30 red ห้ามบิน")</code> คืน false เมื่อไม่รู้จักชื่อ',
    'Chart.set_series': 'ค่าของชุดข้อมูลที่ k (นับจาก 0): <code>color</code> <code>width</code> <code>dash</code> <code>marker</code> <code>axis</code> <code>type</code> <code>trend</code>... เช่น <code>ui.speed.set_series(1, "axis", "y2")</code>',
    'Chart.zoom_to': 'ขยายหมวดที่ from ถึง to (ลำดับจาก 0; กราฟจุดกระจายใช้ค่า X)',
    'Chart.reset_zoom': 'แสดงทั้งหมดอีกครั้ง เหมือนดับเบิลคลิก',
    'Chart.zoomed': 'กำลังขยายอยู่หรือไม่',
    'Chart.show_series': 'แสดงหรือซ่อนชุดที่ k เหมือนคลิกชื่อในคำอธิบาย',
    'Chart.series_shown': 'ชุดที่ k แสดงอยู่หรือไม่',
    'Chart.export_png': 'บันทึกกราฟเป็นภาพ PNG ขนาดเท่าบนจอ (บนเว็บ: ดาวน์โหลดเป็นไฟล์ชื่อนั้น)',
    'Chart.export_svg': 'บันทึกกราฟเป็นภาพ SVG คมทุกขนาด',
    'Chart.export_csv': 'บันทึกตารางของกราฟเป็น CSV (Excel เปิดได้ ภาษาไทยถูก)',
    'Chart.csv': 'ตารางของกราฟเป็นข้อความ CSV',
    'Chart.copy': 'คัดลอกภาพกราฟไปคลิปบอร์ด',
    'Chart.print': 'พิมพ์กราฟ (เปิดหน้าตัวอย่างก่อนพิมพ์)',
    'Chart.value': 'ค่าของหมวดที่ index ในชุดที่ series (นับจาก 0 เหมือนที่ PointClicked ให้มา) ไม่มีค่า = NaN',
    'Chart.label': 'ชื่อของหมวดที่ index เช่น เวลา เดือน',
    'Chart.series_name': 'ชื่อของชุดที่ k ตามแถวแรกของตาราง',
}
