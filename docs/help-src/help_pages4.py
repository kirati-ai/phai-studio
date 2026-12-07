BODY = {}

BODY['css.html'] = r'''
<h1>ตกแต่งหน้าตาด้วย CSS</h1>
<p class="lead">สีพื้น สีตัวอักษร เส้นขอบ มุมมน และตัวหนา ของทุกปุ่มทุกช่องในโปรแกรม มาจากไฟล์ <code>theme.css</code> ไฟล์เดียว แก้ที่เดียวแล้วเปลี่ยนทั้งโปรแกรม ไม่ต้องไล่แก้ทีละปุ่ม</p>

<h2>ทำไมใช้ CSS</h2>
<p>ถ้าเคยทำเว็บมาก่อน จะคุ้นกับ CSS อยู่แล้ว Phai Studio ใช้ CSS ส่วนเล็ก ๆ ที่พอสำหรับบอกว่า control แต่ละแบบ หน้าตาเป็นอย่างไรในแต่ละสถานะ ตัว control ยังเป็นของ Windows จริงทุกตัว CSS แค่บอกสีกับเส้น</p>
<ul>
  <li><b>ทั้งโปรแกรมเป็นสไตล์เดียวกัน</b> ปุ่มทุกปุ่มหน้าตาเหมือนกัน เพราะมาจากกฎเดียวกัน</li>
  <li><b>เปลี่ยนธีมง่าย</b> อยากได้สีหลักเป็นสีน้ำเงิน แก้บรรทัดเดียว</li>
  <li><b>เห็นผลทันที</b> บันทึกไฟล์ CSS แล้วหน้าต่างที่เปิดอยู่เปลี่ยนตามเลย ทั้งในตัวออกแบบและในโปรแกรมที่กำลังรัน</li>
</ul>

<h2>ไฟล์ theme.css อยู่ตรงไหน</h2>
<p>ตอนสร้างโปรเจกต์ใหม่ Phai Studio ใส่ <code>theme.css</code> ไว้ในโฟลเดอร์โปรเจกต์ให้แล้ว เป็นธีมมาตรฐานสีสว่าง มีคำอธิบายทุกบรรทัด เปิดจากหน้าต่าง Project แล้วแก้ได้เลย ตอน build ธีมถูกรวมเข้าไปในโปรแกรม ไม่ต้องแจกไฟล์ CSS แยก</p>
<table>
  <tr><th>เมนู Theme</th><th>ทำอะไร</th></tr>
  <tr><td>New theme from the standard...</td><td>สร้าง <code>theme.css</code> จากธีมมาตรฐาน ข้างไฟล์ฟอร์ม (ฟอร์มต้องบันทึกก่อน)</td></tr>
  <tr><td>Import CSS...</td><td>เลือกไฟล์ CSS ที่มีอยู่แล้ว Phai Studio คัดลอกเข้าโปรเจกต์ให้ แล้วใช้เป็นธีม</td></tr>
  <tr><td>No theme</td><td>เลิกใช้ไฟล์ธีม กลับไปใช้ธีมในตัว</td></tr>
</table>
<div class="note">เมนู View &gt; Light / Dark เปลี่ยนสีของตัว Phai Studio เอง ไม่เกี่ยวกับธีมของโปรแกรมที่คุณสร้าง</div>

<h2>หน้าตาของกฎ</h2>
<pre><code>:root { --accent: #12855f; }

button          { background: #ffffff; border-color: #d4d4d4; border-radius: 4px; }
button:hover    { background: #e7f3ef; border-color: var(--accent); }
button.primary  { background: var(--accent); color: #ffffff; }
#save           { font-weight: 600; }</code></pre>
<p>อ่านว่า: ปุ่มทุกปุ่มพื้นขาว ขอบเทา มุมมน 4 พิกเซล พอเอาเมาส์ชี้ให้พื้นเป็นเขียวอ่อน ปุ่มที่มี class <code>primary</code> เป็นปุ่มสีเขียวตัวหนังสือขาว และปุ่มที่ id เป็น <code>save</code> ให้ตัวหนา</p>

<h2>ตัวเลือก (selector)</h2>
<table>
  <tr><th>เขียนแบบนี้</th><th>หมายถึง</th></tr>
  <tr><td><code>button</code></td><td>control ทุกตัวชนิดนั้น: <code>window label button checkbox radio edit combo list group tabs toolbar statusbar date progress slider menubar tree</code> (ช่องตัวเลขนับเป็น <code>edit</code>)</td></tr>
  <tr><td><code>*</code></td><td>ทุก control</td></tr>
  <tr><td><code>.primary</code></td><td>control ที่ใส่ class นี้ไว้ ในช่อง Class ของหน้าต่าง Properties</td></tr>
  <tr><td><code>#save</code></td><td>control ตัวเดียว ตาม Id ของมัน</td></tr>
  <tr><td><code>:hover :pressed :focus :disabled :selected :checked</code></td><td>สถานะ: เมาส์ชี้ กดค้าง กำลังพิมพ์ ใช้ไม่ได้ ถูกเลือก ถูกติ๊ก ใส่ต่อกันได้ เช่น <code>button.primary:hover</code></td></tr>
  <tr><td><code>button, label</code></td><td>หลายตัวเลือกใช้กฎเดียวกัน คั่นด้วยจุลภาค</td></tr>
</table>
<p>กฎที่เจาะจงกว่าชนะ: id ชนะ class และสถานะ ซึ่งชนะชนิดของ control ถ้าเจาะจงเท่ากัน กฎที่อยู่ล่างกว่าชนะ เหมือนในเว็บ</p>
<div class="note">ไม่มี <code>a b</code> หรือ <code>a &gt; b</code> (ตัวเลือกแบบซ้อนกัน) เพราะหน้าต่างของ Windows วาง control แบน ๆ ไม่ได้ซ้อนเป็นชั้นแบบหน้าเว็บ กฎแบบนั้นจะเดาผลยาก</div>

<h2>สิ่งที่ตั้งได้</h2>
<table>
  <tr><th>property</th><th>ค่า</th></tr>
  <tr><td><code>background</code> <code>color</code> <code>border-color</code></td><td>สี: <code>#rgb</code> <code>#rrggbb</code> <code>#rrggbbaa</code> <code>rgb(r, g, b)</code> ชื่อสีอย่าง <code>white</code> <code>black</code> <code>transparent</code> หรือ <code>var(--ชื่อ)</code></td></tr>
  <tr><td><code>border-width</code> <code>border-radius</code></td><td>พิกเซลที่ขนาดจอ 100% เช่น <code>4</code> หรือ <code>4px</code></td></tr>
  <tr><td><code>accent-color</code></td><td>สีเครื่องหมายถูก จุดของ radio และเส้นใต้แท็บที่เลือก</td></tr>
  <tr><td><code>icon-color</code></td><td>สีไอคอนในแถบเครื่องมือ</td></tr>
  <tr><td><code>font-size</code> <code>font-weight</code></td><td>ขนาดเป็น point เช่น <code>10pt</code> และความหนา <code>400</code> <code>600</code> <code>700</code> หรือ <code>bold</code></td></tr>
</table>

<h2>ตัวแปร: เปลี่ยนสีหลักทั้งโปรแกรมในบรรทัดเดียว</h2>
<p>ตั้งค่าไว้ใน <code>:root</code> แล้วเรียกใช้ด้วย <code>var(--ชื่อ)</code> ธีมมาตรฐานเริ่มจากสีแบรนด์ <code>--brand</code> สีเดียว แล้ว Phai คิดที่เหลือให้เอง: สีหลัก <code>--accent</code> เฉดตอนชี้ ตอนกด สีอ่อนที่รองหลัง สีตัวหนังสือบนสีนั้น และขั้นสี <code>--brand-50</code> ถึง <code>--brand-900</code> เปลี่ยนตัวเดียว ปุ่ม แท็บ ช่องที่ถูกเลือก เปลี่ยนตามหมดทั้งโหมดสว่างและมืด</p>
<pre><code>:root { --brand: #2563eb; }   /* จากเขียวเป็นน้ำเงิน */</code></pre>
<p>ตัวแปรแบ่งเป็นชั้น: สีตั้งต้น (<code>--brand</code> <code>--secondary</code> <code>--danger</code> <code>--success</code> <code>--warning</code> <code>--info</code>), สีตามความหมาย (<code>--surface</code> <code>--text</code> <code>--accent</code> <code>--border</code> ...), ขนาดและจังหวะ (<code>--radius-s/m/l/pill</code> <code>--text-s/m/l/xl</code> <code>--elevation-0..3</code> <code>--motion-fast/normal</code>) กฎของ control ใช้ชั้นความหมายและขนาด ธีมไหนก็ใช้ชื่อชุดเดียวกัน เอาธีมของใครมาใส่โปรแกรมของใครก็เข้ากัน</p>
<p>เฉดที่ธีมไม่ได้บอก Phai คิดให้จากสีนั้น (<code>-hover</code> <code>-pressed</code> <code>-tint</code> <code>-tint-pressed</code> <code>-text</code> <code>-glass</code> <code>-glass-edge</code> และ <code>--on-danger</code> สำหรับตัวหนังสือบนสีแดง) ถ้าธีมบอกเองก็ใช้ของธีม</p>

<h2>สว่าง มืด คอนทราสต์สูง ในไฟล์เดียว</h2>
<p>ธีมหนึ่งไฟล์มีหลายโหมดได้ <code>:root</code> คือโหมดของมันเอง <code>:root.dark</code> และ <code>:root.contrast</code> บอกเฉพาะสิ่งที่เปลี่ยน โปรแกรมเลือกโหมดตามเครื่องหรือตามผู้ใช้ <code>"phai:dark"</code> คือไฟล์มาตรฐานไฟล์เดียวกันในโหมดมืด</p>
<pre><code>@import "phai:light";
:root      { --brand: #2563eb; }
:root.dark { --text: #f5f5f5; }   /* โหมดมืดเปลี่ยนแค่นี้ สีอื่นมาจากธีมมาตรฐาน */</code></pre>

<h2>ตารางรูปแบบ: เจตนา x ลักษณะ x ขนาด</h2>
<p>class ไม่ใช่ชื่อลอย ๆ แต่เป็นแกนที่ผสมกันได้ เลือกแกนละหนึ่ง ใส่ใน Class ของ control เช่น <code>danger outline sm</code></p>
<table>
  <tr><th>แกน</th><th>class</th></tr>
  <tr><td>เจตนา</td><td><code>primary</code> <code>secondary</code> <code>danger</code> <code>success</code> <code>warning</code> <code>info</code></td></tr>
  <tr><td>ลักษณะ</td><td><code>solid</code> <code>soft</code> <code>outline</code> <code>ghost</code> <code>glass</code></td></tr>
  <tr><td>ขนาด</td><td><code>sm</code> <code>md</code> <code>lg</code></td></tr>
</table>
<p>เจตนาอย่างเดียวคือปุ่มทึบสีนั้น ช่องพิมพ์ <code>danger</code> ขอบแดง (กรอกผิด) แถบความคืบหน้า <code>warning</code> สีส้ม ป้าย <code>info</code> ตัวหนังสือสีฟ้า</p>
<p>คนทำธีมเขียนแต่ละลักษณะครั้งเดียว ด้วย <code>.intent</code> และ <code>var(--intent)</code> Phai เขียนให้ครบทุกเจตนาเอง:</p>
<pre><code>button.outline       { background: var(--raised); border-color: var(--intent); color: var(--intent-text); }
button.outline:hover { background: var(--intent-tint); }
/* = ปุ่ม outline สีหลัก และ button.outline.danger, button.outline.success ... ครบทุกสี */</code></pre>
<figure><img class="shot" src="img/theme-variants.png" alt="ตารางรูปแบบ ในธีมสว่าง ธีมมืด และธีมที่เปลี่ยนแค่ --brand" width="760"><figcaption>ฟอร์มเดียวกัน: phai:light, phai:dark (โหมดมืดในไฟล์เดียวกัน) และ phai:light ที่เปลี่ยนแค่ --brand เป็นสีม่วง</figcaption></figure>
<p>ในหน้าต่าง Properties ใต้ Class มีช่อง <b>Intent</b> <b>Look</b> และ <b>Size</b> เลือกแกนละหนึ่งจากรายการ ไม่ต้องพิมพ์ class เอง class อื่นที่มีอยู่ไม่ถูกแตะ</p>

<h2>ให้โปรแกรมเปลี่ยนตามเครื่อง</h2>
<p>ธีมที่เขียน <code>color-scheme: light dark</code> ไว้ใน <code>:root</code> (คำของ CSS เอง) จะเปลี่ยนตามเครื่อง: Windows ตั้งเป็นมืด โปรแกรมใช้โหมด <code>:root.dark</code>, เปิดคอนทราสต์สูง ใช้ <code>:root.contrast</code> และเปลี่ยนทันทีตอนผู้ใช้สลับในการตั้งค่า ไม่ต้องเปิดโปรแกรมใหม่ บนเว็บ เบราว์เซอร์ถามเครื่องเองแบบเดียวกัน ธีมที่ไม่ได้เขียนไว้ อยู่ในโหมดของตัวเองเสมอ เหมือนตอนที่ออกแบบ</p>
<pre><code>@import "phai:light";
:root { color-scheme: light dark; --brand: #2563eb; }</code></pre>

<h2>Theme Editor: โหมดและตารางรูปแบบ</h2>
<p>เมนู <b>Mode</b> ของ Theme Editor เลือกดูและแก้ธีมในโหมดสว่าง มืด หรือคอนทราสต์สูง สีที่ตั้งตอนอยู่ในโหมดมืดจะไปอยู่ใน <code>:root.dark</code> เฉพาะสิ่งที่โหมดนั้นเปลี่ยน และมีข้อ <b>Programs follow the computer's mode</b> ใส่หรือเอา <code>color-scheme</code> ออกให้ Palette มีสีแบรนด์และสีของทุกเจตนา เลือก control ทางซ้ายแล้วเลือก class จากช่องข้างหัวข้อ (เช่น <code>.danger</code>) เพื่อดูและแก้ <code>button.danger</code> ตัวอย่างทางขวาเปลี่ยนตามทันที</p>
<figure><img class="shot" src="img/theme-editor-mode.png" alt="Theme Editor ในโหมดมืด แก้ปุ่ม button.danger" width="760"><figcaption>Theme Editor ในโหมดมืด เลือกปุ่มกับ class .danger: ปุ่มในตัวอย่างเป็นสีแดงอ่อนของโหมดมืด</figcaption></figure>

<h2>คลังธีม: บรรทัดเดียว ทั้งโปรเจกต์เปลี่ยน</h2>
<p>ชุดธีม (theme pack) คือโฟลเดอร์หนึ่ง: <code>theme.css</code> กับ <code>theme.toml</code> ที่บอกชื่อ ชื่อไทย ใช้ทำอะไร ใครทำ รุ่น สัญญาอนุญาต และธีมที่ต่อยอดมา (ฟอนต์ ไอคอน ภาพฉากหลัง และ <code>preview.png</code> วางไว้ข้างกันได้) ไผ่มีชุดในตัวให้เลือกแล้ว ทุกชุดมีโหมดสว่างและมืด ผ่านการตรวจความครบและสีตัดกัน:</p>
<table>
<tr><th>ชุด</th><th>นำเข้าด้วย</th><th>ลักษณะ</th></tr>
<tr><td>ไผ่</td><td><code>phai:light</code></td><td>ธีมมาตรฐาน สีเขียวไผ่</td></tr>
<tr><td>มหาสมุทร</td><td><code>phai:ocean</code></td><td>น้ำเงินเข้ม โหมดมืดเป็นน้ำเงินยามค่ำ</td></tr>
<tr><td>ราชา</td><td><code>phai:royal</code></td><td>ม่วง</td></tr>
<tr><td>อาทิตย์ตก</td><td><code>phai:sunset</code></td><td>ส้มอบอุ่น</td></tr>
<tr><td>กุหลาบ</td><td><code>phai:rose</code></td><td>ชมพูกุหลาบเข้ม</td></tr>
<tr><td>เขียวน้ำทะเล</td><td><code>phai:teal</code></td><td>เขียวอมฟ้า</td></tr>
<tr><td>แกรไฟต์</td><td><code>phai:graphite</code></td><td>เทาเงียบ โหมดมืดเป็นสีหินชนวน</td></tr>
<tr><td>กระดาษ</td><td><code>phai:paper</code></td><td>หมึกน้ำตาลบนกระดาษสีนวล</td></tr>
<tr><td>แก้วไผ่</td><td><code>phai:glass</code></td><td>หน้าตาของ Phai OS บนทุกแพลตฟอร์ม ปุ่มเป็นหยดน้ำใส</td></tr>
<tr><td>ป่าไผ่</td><td><code>phai:grove</code></td><td>แก้วไผ่ในป่าไผ่ที่วาดด้วยโค้ด การ์ดแก้วฝ้า</td></tr>
</table>
<p>เลือกที่ <b>Tools &gt; Theme &gt; Theme Gallery</b> (หรือเมนู <b>Gallery</b> ใน Theme Editor) Studio เขียนบรรทัดแรกของ <code>theme.css</code> ของโปรเจกต์ให้ แล้วเขียนโค้ดของทุกฟอร์มใหม่ ทุกฟอร์มที่ใช้ธีมของโปรเจกต์ ทุกแพลตฟอร์ม (Windows เว็บ Phai OS) หน้าออกแบบ และโปรแกรม debug ที่รันอยู่ เปลี่ยนตาม สิ่งที่ไฟล์เขียนต่อจากบรรทัดนั้น (ของโปรเจกต์เอง) ยังชนะเสมอ ฟอร์มที่ตั้งธีมของตัวเองไว้ Studio บอกชื่อให้รู้</p>
<pre><code>@import "phai:ocean";
button { border-radius: 10px; }   /* ของโปรเจกต์เอง ชนะชุดธีม */</code></pre>
<p>อยากได้โหมดมืดของชุดธีมตลอดเวลา เขียน <code>:root { color-scheme: dark; }</code> (คำของ CSS เอง เหมือนในเบราว์เซอร์) อยากให้เปลี่ยนตามเครื่อง เขียน <code>color-scheme: light dark</code></p>
<figure><img class="shot" src="img/theme-gallery.png" alt="ฟอร์มตารางรูปแบบในชุดธีม ไผ่ มหาสมุทร อาทิตย์ตก กระดาษ แกรไฟต์โหมดมืด และแก้วไผ่" width="760"><figcaption>ฟอร์มเดียวกันในหกชุดธีม: เปลี่ยนแค่บรรทัด @import บรรทัดเดียว</figcaption></figure>
<p><b>ชุดธีมของใครก็ได้</b>: <b>Import Theme Pack...</b> เลือก <code>theme.css</code> หรือ <code>theme.toml</code> ของชุดนั้น Studio คัดลอกทั้งโฟลเดอร์เข้า <code>themes/&lt;ชื่อ&gt;/</code> ของโปรเจกต์ (โปรเจกต์พกทุกอย่างที่มันสร้างจาก) แล้วนำเข้าด้วยเส้นทาง <code>@import "themes/ocean2/theme.css";</code> โปรแกรมที่ build แล้วพกไฟล์ของชุดไปในตัว ไม่ต้องมีโฟลเดอร์อยู่ข้างโปรแกรม <b>Save Theme to Your Library...</b> บันทึกธีมของโปรเจกต์เป็นชุดในคลังของคุณ (<code>%APPDATA%\Phai Studio\themes</code>) ใช้กับโปรเจกต์อื่นได้ หรือส่งโฟลเดอร์ให้คนอื่น <code>phai-studio check</code> บอกชุดธีมของโปรเจกต์ที่อ่านไม่ได้</p>

<h2>ฉากป่าไผ่และแก้วฝ้า</h2>
<p>หน้าต่างมีฉากหลังเป็นป่าไผ่ที่วาดด้วยโค้ดได้ (ต้นไผ่หลายชั้น ข้อปล้อง ใบ แสงลอด หมอกระหว่างชั้น ไหวช้าๆ) เขียนบรรทัดเดียวในธีม:</p>
<pre><code>window { background-image: grove(#1f8a4c, 4, 1); }   /* สี, จำนวนชั้น 1-8, ความเร็ว (0 = นิ่ง) */
window { background-image: grove(var(--accent)); }   /* สีหลักของธีม ชั้นและความเร็วตามของไผ่ */</code></pre>
<p>ป่าไผ่ฉากเดียวกันทุกเครื่อง: Windows และ Phai OS วาดด้วย CPU (ไม่ต้องมีการ์ดจอ) บนเว็บเป็นภาพ SVG ข้างหน้าเว็บที่ไหวเองโดยไม่ต้องมีสคริปต์ เครื่องที่ตั้งให้ลดการเคลื่อนไหว ป่าไผ่หยุดนิ่ง control ที่ไม่มีพื้นของตัวเอง (ตัวหนังสือ ปุ่มแก้ว) มองทะลุเห็นป่าไผ่</p>
<p><b>แก้วฝ้า</b> ใช้คำของ CSS เอง <code>backdrop-filter: blur(14px)</code> กับพื้นโปร่งใส สิ่งที่อยู่ข้างหลังเบลอลงตามที่บอก มุมโค้งและขอบตามธีม และ control ที่วางบนแผงเห็นแก้วฝ้าของแผง เว็บใช้ของเบราว์เซอร์เอง:</p>
<pre><code>panel.card { backdrop-filter: blur(14px); background: rgba(255, 255, 255, 0.07);
             border-color: rgba(255, 255, 255, 0.2); border-radius: 14px; }</code></pre>
<p>ขอบของแก้วมีแสง ทิศของแสงตามเมาส์ (บนเว็บตามการเอียงมือถือด้วย) และวาดทับบนแก้ว ไม่ถูกเบลอ</p>
<p><b>กระจกสะท้อน</b> ก็ใช้คำของ CSS เอง: <code>brightness()</code> และ <code>saturate()</code> ใน <code>backdrop-filter</code> ทำให้ด้านหลังสว่างและสีจัดขึ้น ส่วน <code>background-image</code> แบบโปร่งใสเป็นแถบเงาสะท้อน:</p>
<pre><code>panel.mirror { backdrop-filter: blur(3px) brightness(1.3) saturate(1.4);
               background-image: linear-gradient(160deg, rgba(255, 255, 255, 0.28), rgba(255, 255, 255, 0) 60%);
               border-color: rgba(255, 255, 255, 0.45); border-radius: 14px; }</code></pre>
<figure><img class="shot" src="img/theme-mirror.png" alt="แผงแก้วฝ้าและแผงกระจกสะท้อนบนป่าไผ่" width="640"><figcaption>ซ้าย แก้วฝ้า (card) ขวา กระจกสะท้อน (mirror)</figcaption></figure>
<p>คลังธีมมีชุด <b>ป่าไผ่</b> (<code>phai:grove</code>) ที่รวมไว้แล้ว: แก้วไผ่ + ป่าไผ่หลังทุกหน้าต่าง + การ์ดแก้วฝ้า + <code>panel.mirror</code></p>
<figure><img class="shot" src="img/theme-grove.png" alt="ฟอร์มเข้าสู่ระบบบนป่าไผ่ การ์ดเป็นแก้วฝ้า บน Windows และ Phai OS" width="760"><figcaption>ฟอร์มเดียวกัน ธีมเดียวกัน: ซ้าย Windows ขวา Phai OS การ์ดเบลอป่าไผ่ข้างหลัง ตัวหนังสือนอกการ์ดเห็นป่าไผ่ชัด</figcaption></figure>
<p>ปุ่มหรือ control อื่นที่เขียน <code>backdrop-filter</code> ก็เป็นแก้วฝ้าได้ (ข้างในขอบโค้งเบลอ นอกขอบยังคม) บนเว็บ ถ้าเบราว์เซอร์มี WebGL ป่าไผ่วาดเป็นสามมิติ (ยกมาจาก glass.js ของ Phai OS) มีเลนส์หักแสงที่ขอบของทุก control ที่เป็นแก้วฝ้า และแสงขอบตามการเอียงมือถือหรือเมาส์ ถ้าไม่มี WebGL หรือปิด JavaScript ก็ใช้ภาพ SVG แทน บน Windows และ Phai OS เครื่องที่มีการ์ดจอก็วาดป่าไผ่ฉากเดียวกันนี้ (เลนส์และแสงขอบที่การ์ดแก้วฝ้า) ด้วยการ์ดจอ เครื่องที่ไม่มีใช้ป่าไผ่ที่ CPU วาด</p>
<figure><img class="shot" src="img/theme-glass-web.png" alt="ป่าไผ่สามมิติบนหน้าเว็บ การ์ดแก้วฝ้ามีแสงขอบ" width="640"><figcaption>หน้าเว็บที่ Studio สร้าง: ป่าไผ่สามมิติ การ์ดแก้วฝ้ามีแสงที่ขอบ</figcaption></figure>

<h2>Theme Editor: ดูสามแพลตฟอร์ม</h2>
<p>เมนู <b>ดูตัวอย่าง</b> ของ Theme Editor เลือกได้ว่าจะดูธีมบน <b>Windows</b> (control จริงของ Windows), <b>Phai OS</b> (ฟอร์มที่ phai-surface วาด), <b>เว็บ</b> (หน้าที่ Studio สร้างเว็บ วาดด้วย Phai Web Runtime) หรือ <b>ทั้งสาม</b> พร้อมกัน แก้สีหรือ property แล้วทั้งสามเปลี่ยนตามเมื่อหยุดแก้ครู่หนึ่ง ตามโหมดที่เลือกในเมนูโหมด (สว่าง มืด คอนทราสต์สูง)</p>
<figure><img class="shot" src="img/theme-editor-three.png" alt="Theme Editor แสดงธีมป่าไผ่บน Windows Phai OS และเว็บพร้อมกัน" width="760"><figcaption>ธีมเดียว สามแพลตฟอร์ม: ซ้าย control ของ Windows ขวาบน Phai OS ขวาล่างหน้าเว็บ</figcaption></figure>

<h2>แก้นิดเดียว ไม่ต้องคัดลอกทั้งไฟล์</h2>
<p>ถ้าชอบธีมมาตรฐานอยู่แล้ว แค่อยากเปลี่ยนบางอย่าง เขียนไฟล์ของตัวเองสั้น ๆ แบบนี้ได้</p>
<pre><code>@import "phai:light";          /* หรือ "phai:dark" ธีมมืด */

:root  { --brand: #2563eb; }
button { border-radius: 10px; }</code></pre>
<p><code>@import "other.css";</code> ดึงไฟล์อื่นที่อยู่ข้างกันเข้ามาได้ด้วย</p>

<h2>แก้ทีละตัวในหน้าต่าง Properties</h2>
<p>ในหัวข้อ Appearance ของหน้าต่าง Properties มี Back colour, Fore colour, Border colour, Corner radius และ Font ตั้งให้ control ตัวเดียวได้ ค่าที่ตั้งตรงนี้ทับธีม เหมาะกับจุดพิเศษที่มีจุดเดียว ถ้าหลายตัวต้องหน้าตาเหมือนกัน ใส่ class ให้ทั้งหมด แล้วเขียนกฎใน CSS ทีเดียวดีกว่า</p>

<h2>ถ้าเขียนผิด</h2>
<p>ถ้า CSS มีจุดที่อ่านไม่ออก Phai Studio จะบอกว่าผิดบรรทัดไหน และหน้าต่างใช้ธีมเดิมไปก่อน ไม่ข้ามกฎที่ผิดไปเงียบ ๆ เพราะธีมที่ใช้ได้ครึ่งเดียว จะดูเหมือน control เสีย</p>

<h2>ลองทำ</h2>
<ol>
  <li>ลากปุ่มลงฟอร์ม ในหน้าต่าง Properties พิมพ์ <code>danger</code> ในช่อง Class</li>
  <li>เปิด <code>theme.css</code> แล้วเพิ่มกฎ <code>button.danger { background: #dc2626; color: white; }</code> บันทึกไฟล์</li>
  <li>ดูปุ่มในตัวออกแบบเปลี่ยนเป็นสีแดง แล้วลองเพิ่ม <code>button.danger:hover</code> ให้สีเข้มขึ้นตอนเอาเมาส์ชี้</li>
</ol>
'''

BODY['database.html'] = r'''
<h1>ทำงานกับฐานข้อมูล</h1>
<p class="lead">หน้าต่าง Server Explorer ของ Phai Studio ต่อฐานข้อมูล MySQL / MariaDB, PostgreSQL และไฟล์ SQLite ได้ ดูตาราง ดูข้อมูล เขียนคำสั่ง SQL และสร้างโค้ด Rust สำหรับอ่านตารางให้ เหมือน Server Explorer ของ Visual Studio</p>

<h2>เปิด Server Explorer</h2>
<p>เมนู View &gt; Server Explorer หรือ Data &gt; Server Explorer หรือกด <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> หน้าต่างจะอยู่ข้างหน้าต่าง Project มีหัวข้อ Data Connections เป็นรากของทุกการเชื่อมต่อ</p>

<h2>เพิ่มการเชื่อมต่อ</h2>
<ol>
  <li>Data &gt; Add Connection... หรือคลิกขวาที่ Data Connections แล้วเลือก Add Connection...</li>
  <li>เลือกชนิด: MySQL / MariaDB, PostgreSQL หรือ SQLite file...</li>
  <li>ถ้าเป็น MySQL หรือ PostgreSQL กรอก Server (เช่น <code>localhost</code>) Port User Password และ Database (เว้นว่างได้ จะเห็นทุกฐานข้อมูลที่มีสิทธิ์)</li>
  <li>ถ้าเป็น SQLite เลือกไฟล์ <code>.db</code> ที่มีอยู่ หรือพิมพ์ชื่อไฟล์ใหม่ SQLite จะสร้างให้</li>
  <li>Phai Studio ลองเชื่อมต่อก่อนเก็บ ถ้าสำเร็จจะบอกชนิดและเวอร์ชันของฐานข้อมูลที่แถบสถานะ</li>
</ol>
<table>
  <tr><th>ฐานข้อมูล</th><th>พอร์ตปกติ</th><th>ผู้ใช้ที่ใส่ไว้ให้</th></tr>
  <tr><td>MySQL / MariaDB</td><td>3306</td><td>root</td></tr>
  <tr><td>PostgreSQL</td><td>5432</td><td>postgres</td></tr>
  <tr><td>SQLite</td><td>ไม่มี (เป็นไฟล์)</td><td>ไม่มี</td></tr>
</table>
<div class="note">ถ้าต่อเซิร์ฟเวอร์ข้ามอินเทอร์เน็ต ให้ติ๊ก <b>Encrypt the connection (TLS)</b> ข้อมูลกับรหัสผ่านจะถูกเข้ารหัสระหว่างทาง ส่วน <b>Trust the server's own certificate</b> ใช้กับเซิร์ฟเวอร์ที่ใช้ใบรับรองที่ทำเอง Phai Studio จำการเชื่อมต่อไว้ให้ รหัสผ่านถูกเก็บแบบเข้ารหัสด้วยระบบของ Windows</div>

<h2>ดูโครงสร้าง</h2>
<p>กดลูกศรหน้าการเชื่อมต่อ จะเห็นฐานข้อมูล ใต้ฐานข้อมูลคือตารางและ view ใต้ตารางคือคอลัมน์ พร้อมชนิดข้อมูล และบอกว่าเป็นคีย์หลักหรือเว้นว่างได้ไหม Phai Studio อ่านจากเซิร์ฟเวอร์ตอนเปิดกิ่งนั้นครั้งแรก ถ้ามีคนแก้ฐานข้อมูลระหว่างนั้น คลิกขวาแล้วเลือก Refresh</p>

<h2>คลิกขวาทำอะไรได้บ้าง</h2>
<table>
  <tr><th>คลิกขวาที่</th><th>คำสั่ง</th></tr>
  <tr><td>การเชื่อมต่อ</td><td>New Query, New Database..., Refresh, Close Connection, Add Connection..., Delete Connection</td></tr>
  <tr><td>ฐานข้อมูล</td><td>New Query, New Table..., Refresh</td></tr>
  <tr><td>ตาราง</td><td>Show Table Data, Design Table, Script as SQL, New Query, Copy code for a program, Add to Form, Refresh</td></tr>
  <tr><td>view</td><td>Show Table Data, New Query, Refresh</td></tr>
</table>
<ul>
  <li><b>Show Table Data</b> แสดงข้อมูลในตาราง ที่แท็บ Results ด้านล่าง แก้ค่าในตารางผลลัพธ์ได้โดยตรง</li>
  <li><b>Design Table</b> เปิดตัวออกแบบฐานข้อมูล (Database Designer) เป็นหน้าต่างของตัวเอง ด้านซ้ายเลือกฐานข้อมูลและตารางได้แบบ phpMyAdmin ด้านขวาเป็นแท็บ Columns, Indexes และ Foreign Keys แก้ชื่อ ชนิดข้อมูล เว้นว่างได้ไหม คีย์หลัก ตัวเลขรันอัตโนมัติ และค่าเริ่มต้น ได้ด้วยการคลิก ด้านล่างมีคำสั่ง SQL ที่จะใช้แก้ตาราง เขียนให้ดูไปพร้อมกัน กด Update หรือ <kbd>Ctrl</kbd>+<kbd>S</kbd> เพื่อแก้ตารางจริง</li>
  <li><b>New Table...</b> เปิดตัวออกแบบเดียวกัน สำหรับสร้างตารางใหม่ในฐานข้อมูลนั้น</li>
  <li><b>New Database...</b> (คลิกขวาที่การเชื่อมต่อ หรือปุ่มในตัวออกแบบ) สร้างฐานข้อมูลใหม่ MySQL ใช้ utf8mb4 PostgreSQL ใช้ UTF8 เก็บภาษาไทยได้ สร้างเสร็จเปิดตารางแรกให้ออกแบบต่อ ถ้าการเชื่อมต่อไม่ได้ระบุฐานข้อมูลและบนเซิร์ฟเวอร์ยังไม่มีเลย Phai Studio จะให้สร้างก่อน</li>
  <li><b>Close Connection</b> พับการเชื่อมต่อและปล่อยที่อ่านไว้ กางออกอีกครั้งเพื่อเชื่อมต่อใหม่</li>
  <li><b>Script as SQL</b> เปิดคำสั่ง <code>CREATE TABLE</code> ของตารางนี้ พร้อมตัวอย่างคำสั่งแก้ตารางที่ใส่ <code>--</code> ไว้ เอา <code>--</code> หน้าบรรทัดที่ต้องการออก แล้วกด <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> เพื่อแก้ตาราง</li>
</ul>

<h2>เขียนและรันคำสั่ง SQL</h2>
<ol>
  <li>Data &gt; New Query หรือคลิกขวาแล้ว New Query จะเปิดไฟล์ <code>Query1.sql</code> บรรทัดแรกบอกว่าต่อกับเซิร์ฟเวอร์และฐานข้อมูลไหน</li>
  <li>พิมพ์คำสั่ง เช่น <code>SELECT * FROM customers WHERE active = 1;</code></li>
  <li>กด <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd> (Data &gt; Execute Query) ผลลัพธ์จะขึ้นที่แท็บ Results ถ้าเป็นคำสั่งแก้ข้อมูล จะบอกว่าเปลี่ยนไปกี่แถว</li>
</ol>
<p>ใส่หลายคำสั่งในไฟล์เดียวได้ ผลที่แสดงคือผลของคำสั่งสุดท้ายที่มีแถวข้อมูล</p>
<div class="note">คำสั่ง <code>UPDATE</code> และ <code>DELETE</code> ที่ไม่มี <code>WHERE</code> จะแก้หรือลบทุกแถวในตาราง ควรลองกับฐานข้อมูลทดลองก่อน และสำรองข้อมูลจริงไว้เสมอ</div>

<h2>ใส่ตารางลงฟอร์ม (Data binding)</h2>
<p>วิธีที่เร็วที่สุดในการทำโปรแกรมจัดการข้อมูล เหมือนลากตารางจากหน้าต่าง Data Sources ของ Visual Studio:</p>
<ol>
  <li>เปิดฟอร์มของโปรเจกต์ไว้ในตัวออกแบบ</li>
  <li>ใน Server Explorer คลิกขวาที่ตาราง แล้วเลือก <b>Add to Form</b></li>
  <li>Phai Studio วางตารางข้อมูล (Data grid) ที่ผูกกับตารางนั้นลงในฟอร์ม พร้อมปุ่ม <b>Reload</b> และ <b>Save</b> ด้านล่าง แล้วกด <kbd>Ctrl</kbd>+<kbd>S</kbd> บันทึกฟอร์ม</li>
  <li>กด <kbd>F5</kbd> โปรแกรมจะโหลดข้อมูลมาแสดงเองตอนเปิดหน้าต่าง</li>
</ol>
<p>ในโปรแกรมที่รัน:</p>
<ul>
  <li>ดับเบิลคลิกช่องเพื่อแก้ค่า กด <kbd>Enter</kbd> เพื่อเก็บ</li>
  <li>ดับเบิลคลิกใต้แถวสุดท้ายเพื่อเพิ่มแถวใหม่ ช่องที่เว้นว่างจะใช้ค่าเริ่มต้นของตาราง เช่น รหัสที่รันเอง</li>
  <li>เลือกแถวแล้วกด <kbd>Delete</kbd> เพื่อเอาแถวออก</li>
  <li>กด <b>Save</b> เพื่อบันทึกทุกอย่างที่แก้ลงฐานข้อมูลทีเดียว แล้วโหลดใหม่ให้ ถ้ายังไม่กด Save ข้อมูลในฐานข้อมูลยังไม่เปลี่ยน กด <b>Reload</b> เพื่อทิ้งที่แก้และโหลดใหม่</li>
  <li>ช่องที่เขียนว่า <code>NULL</code> คือไม่มีค่า</li>
</ul>
<p>ครั้งแรกที่ใส่ตารางลงฟอร์ม Phai Studio เตรียมโปรเจกต์ให้ด้วย:</p>
<ul>
  <li><code>src/data_sources.rs</code> บอกว่าข้อมูลอยู่ที่เซิร์ฟเวอร์ไหน (เหมือน connection string ของ WinForms) แก้ไฟล์นี้ได้ เช่น ตอนย้ายไปใช้เซิร์ฟเวอร์จริง รหัสผ่านไม่ได้เขียนไว้ในไฟล์ แต่อ่านจากตัวแปรสภาพแวดล้อม <code>PHAI_DB_PASSWORD</code></li>
  <li>เพิ่ม <code>phai-data</code> ใน <code>Cargo.toml</code> และ <code>mod data_sources;</code> ใน <code>main.rs</code></li>
  <li>เพิ่มคำแปลไทยของปุ่ม Reload และ Save ในตารางคำแปล</li>
</ul>
<p>ในโค้ดของฟอร์มสั่งเองได้ด้วย <code>ui.reload_customers()</code> และ <code>ui.save_customers()</code> (ชื่อตามตาราง) หัวคอลัมน์แสดงชื่อคอลัมน์ในฐานข้อมูลตามจริง ถ้าแก้หัวคอลัมน์ในฟอร์มเป็นคำอื่น คำนั้นจะแปลไทยได้เหมือนข้อความอื่น</p>
<div class="note">การแก้และลบแถวต้องรู้ว่าแถวไหนคือแถวไหน ตารางจึงต้องมีคีย์หลัก (primary key) ตารางที่ไม่มีคีย์หลักจะเพิ่มแถวได้อย่างเดียว ถ้าเป็น SQLite โปรแกรมจะเปิดไฟล์ฐานข้อมูลตามพาธที่เลือกตอนเพิ่มการเชื่อมต่อ ถ้าจะแจกโปรแกรม ให้แก้พาธใน <code>data_sources.rs</code> ให้ชี้ไปที่ไฟล์บนเครื่องผู้ใช้</div>

<h2>ตกแต่ง Data grid แบบ DevExpress</h2>
<p>Data grid ของ Phai Studio ตั้งค่าได้ทั้งตารางและทีละคอลัมน์ คล้าย GridControl ของ DevExpress ทุกอย่างที่ตั้งในตัวออกแบบ จะเหมือนกันตอนโปรแกรมรัน</p>
<p><b>ทีละคอลัมน์</b> เลือก grid แล้วกด <b>...</b> ที่ Columns ในหน้าต่าง Properties (หรือ Edit Columns... จากปุ่มลูกศรเล็กที่มุม grid) จะเปิดหน้าต่าง Grid Columns ด้านซ้ายเป็นรายการคอลัมน์ มีปุ่ม Add, Remove, Move Up, Move Down และ <b>Retrieve Fields</b> ที่ดึงฟิลด์ของตารางที่ผูกไว้มาให้ ด้านขวาเป็นค่าของคอลัมน์ที่เลือก:</p>
<table>
  <tr><th>ค่า</th><th>ใช้ทำอะไร</th></tr>
  <tr><td>Caption, Field name, Width</td><td>หัวคอลัมน์ ฟิลด์ในตารางที่ผูก และความกว้าง</td></tr>
  <tr><td>Visible</td><td>ซ่อนคอลัมน์ได้ ค่ายังอยู่ เช่น รหัสที่โปรแกรมต้องใช้</td></tr>
  <tr><td>Alignment</td><td>ชิดซ้าย กลาง หรือขวา (ตัวเลขควรชิดขวา)</td></tr>
  <tr><td>Read only</td><td>ดูได้อย่างเดียว แก้ไม่ได้</td></tr>
  <tr><td>Edited as</td><td>แก้ด้วยช่องข้อความ ตัวเลข ปฏิทิน ช่องติ๊ก หรือรายการเลือก (ใส่ตัวเลือกที่ Drop-down items คั่นด้วยจุลภาค)</td></tr>
  <tr><td>Sorted, ปุ่มเรียง, ลากความกว้าง</td><td>เรียงตอนเปิด, คลิกหัวคอลัมน์เพื่อเรียงได้ไหม, ลากขอบหัวคอลัมน์ได้ไหม</td></tr>
  <tr><td>Display format</td><td>รูปแบบที่แสดง ค่าที่เก็บไม่เปลี่ยน: <code>n2</code> 1,234.50, <code>c2</code> ฿1,234.50, <code>p0</code> 15%, <code>d</code> 21/11/2026, <code>dt</code> มีเวลาด้วย</td></tr>
  <tr><td>Footer total</td><td>ผลรวมใต้คอลัมน์: Sum, Count, Average, Min, Max</td></tr>
  <tr><td>Format Rules</td><td>ใส่สีตามค่า กฎละบรรทัด เช่น <code>&gt; 1000 back=#ffe4e4 fore=#b00020 row</code> (ใส่ <code>row</code> เพื่อใส่สีทั้งแถว) เงื่อนไข: <code>= != &gt; &gt;= &lt; &lt;= contains empty notempty</code></td></tr>
  <tr><td>Group the rows by this column</td><td>จัดกลุ่มแถวตามค่าในคอลัมน์นี้ มีหัวกลุ่ม เช่น "Status: Paid (3)" คลิกเพื่อพับ</td></tr>
</table>
<p><b>ทั้งตาราง</b> อยู่ในหน้าต่าง Properties: AlternateRowColor (สีแถวเว้นแถว), HeaderBackColor และ HeaderForeColor (สีหัวตาราง), RowHeight, ShowFooter, ShowColumnHeaders, ColumnAutoWidth, AllowAddRows, AllowDeleteRows, EditorShowMode (ดับเบิลคลิก คลิก หรือ F2), EnterMoveNextColumn, AllowColumnMoving, FindPanel, FindFilter, CopyColumnHeaders และ Border colour / Border width สำหรับเส้นขอบ</p>
<p>ในโปรแกรมที่รัน:</p>
<ul>
  <li><kbd>Ctrl</kbd>+<kbd>F</kbd> เปิดช่องค้นหาเหนือหัวตาราง พิมพ์แล้วเหลือเฉพาะแถวที่มีคำนั้น (ปิด FindFilter ถ้าอยากแค่ไฮไลต์) <kbd>Enter</kbd> ไปแถวถัดไป <kbd>Esc</kbd> ปิด แถวที่ถูกกรองออกยังอยู่ กด Save ก็บันทึกด้วย</li>
  <li>คลิกหัวคอลัมน์เพื่อเรียง คลิกอีกครั้งเพื่อกลับด้าน</li>
  <li><kbd>Ctrl</kbd>+<kbd>C</kbd> คัดลอกแถวที่เลือกพร้อมหัวคอลัมน์ วางใน Excel ได้เลย <kbd>Ctrl</kbd>+<kbd>V</kbd> วางจาก Excel ลงตาราง <kbd>Ctrl</kbd>+<kbd>A</kbd> เลือกทุกแถว</li>
</ul>
<p>ในโค้ดสั่งได้ด้วย เช่น <code>ui.customers.sort_by(1, true)</code>, <code>ui.customers.find("สมชาย")</code>, <code>ui.customers.selected_rows()</code>, <code>ui.customers.export_csv("customers.csv")</code> (เปิดใน Excel แล้วภาษาไทยไม่เพี้ยน)</p>
<div class="note">ในเว็บแอป (PWA) สีแถวเว้นแถว สีหัวตาราง การจัดวาง และคอลัมน์ที่ซ่อน แสดงเหมือนกัน ส่วนรูปแบบตัวเลข ผลรวม กฎสี การจัดกลุ่ม และช่องค้นหา มีเฉพาะโปรแกรม Windows</div>

<h2>ให้โปรแกรมของคุณอ่านฐานข้อมูล</h2>
<p>คลิกขวาที่ตาราง แล้วเลือก <b>Copy code for a program</b> Phai Studio จะคัดลอกโค้ด Rust ลงคลิปบอร์ดให้ วางในไฟล์ของคุณได้เลย ในโค้ดมี:</p>
<ul>
  <li>ฟังก์ชัน <code>connection()</code> ที่บอกว่าต่อเซิร์ฟเวอร์ไหน</li>
  <li><code>struct</code> หนึ่งแถวของตาราง ชื่อฟิลด์และชนิดตรงกับคอลัมน์ คอลัมน์ที่เว้นว่างได้จะเป็น <code>Option</code></li>
  <li>ฟังก์ชัน <code>all_ชื่อตาราง()</code> ที่อ่านทุกแถว คืนค่าเป็น <code>Vec</code> ของ struct นั้น</li>
</ul>
<p>โค้ดนี้ใช้ <code>phai-data</code> ตัวเดียวกับที่ Server Explorer ใช้ ให้เพิ่มใน <code>Cargo.toml</code> ของโปรเจกต์ตามบรรทัดแรกของโค้ด</p>
<div class="note">โค้ดที่สร้างให้ไม่ได้เขียนรหัสผ่านลงในโค้ด แต่อ่านจากตัวแปรสภาพแวดล้อม <code>PHAI_DB_PASSWORD</code> เพราะโค้ดมักถูกแชร์หรือขึ้น Git รหัสผ่านไม่ควรอยู่ในนั้น</div>

<h2>ลองทำ: สมุดรายชื่อลูกค้าด้วย SQLite</h2>
<p>SQLite ไม่ต้องติดตั้งเซิร์ฟเวอร์ ฐานข้อมูลทั้งก้อนเป็นไฟล์เดียว เหมาะกับการหัด</p>
<ol>
  <li>Data &gt; Add Connection... เลือก SQLite file... แล้วตั้งชื่อไฟล์ใหม่ <code>shop.db</code></li>
  <li>คลิกขวาที่การเชื่อมต่อ แล้ว New Query พิมพ์คำสั่งข้างล่าง แล้วกด <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>E</kbd></li>
</ol>
<pre><code>CREATE TABLE customers (
    id    INTEGER PRIMARY KEY,
    name  TEXT NOT NULL,
    phone TEXT
);
INSERT INTO customers (name, phone) VALUES ('สมชาย ใจดี', '081-234-5678');
INSERT INTO customers (name, phone) VALUES ('Monrak Net', '02-111-2222');
SELECT * FROM customers;</code></pre>
<ol start="3">
  <li>ดูผลที่แท็บ Results แล้วคลิกขวาที่การเชื่อมต่อ เลือก Refresh จะเห็นตาราง <code>customers</code></li>
  <li>เปิดฟอร์มหลักของโปรเจกต์ คลิกขวาที่ตาราง <code>customers</code> เลือก Add to Form บันทึกฟอร์ม แล้วกด <kbd>F5</kbd> ลองแก้ชื่อลูกค้า เพิ่มลูกค้าใหม่ แล้วกด Save</li>
</ol>
'''
