# What each Toolbox control does more on a form for Phai OS (platform = "phai"), as a section of
# its own page: the owner, 2026-12-06: "เพิ่มความสามารถของ control แต่ละตัว ไม่ใช่มี control ใหม่".
# The classes are those Phai Studio offers in Class there (phai_form::surface::classes_for).

INTRO = ('<h2>บนฟอร์ม Phai OS</h2><p>ฟอร์มที่ตั้ง <code>platform = "phai"</code> วาดด้วย phai-surface เป็นแก้วหยดน้ำแบบ Phai OS '
         'control ตัวเดิมนี้ทำได้มากขึ้นด้วยช่อง <b>Class</b> ในหน้าต่าง Properties ซึ่งบนฟอร์ม Phai OS จะมีรายการให้เลือกตามชนิดของมัน '
         '(ไม่ต้องหา control ใหม่ในกล่องเครื่องมือ) ดูเพิ่มที่ <code>docs/phaiform.md</code> หัวข้อ "ฟอร์มของ Phai OS"</p>')


def rows(items):
    return '<ul>' + ''.join(f'<li><code>{c}</code> - {t}</li>' for c, t in items) + '</ul>'


def pre(text):
    import html
    return '<pre><code>' + html.escape(text.strip('\n')) + '</code></pre>'


# Not on the web until the owner has finished the ribbon (the owner, 2026-12-08: "ribbon มันยังไม่สมบูรณ์นะ"
# "อย่าพึ่งอัพขึ้นเว็บเลย ขอแก้ไขก่อน"): True puts the rows and the sections back, with img/phai-ribbon.png
# (its picture waits in data/drafts/; take a new one of the finished ribbon).
RIBBON_READY = False
RIBBON_ROWS = [
    ('ribbon', 'ริบบอนแบบโปรแกรมเอกสาร: แท็บ กลุ่ม ปุ่มใหญ่ ปุ่มเล็ก ช่องฟอนต์ การ์ดสไตล์ (ดูหัวข้อข้างล่าง)'),
    ('backstage', 'หน้า "ไฟล์" เต็มหน้าต่าง: ไฟล์ล่าสุด แม่แบบ เปิด ข้อมูล และหน้าของโปรแกรมเอง (ดูหัวข้อข้างล่าง)'),
] if RIBBON_READY else []

# The ribbon and the File page, lifted from docs/phaiform.md (phai-office's session made them for
# ใบไผ่, 2026-12-07 and 08; the owner: "ให้มันยิ่งใหญ่อลังการงานสร้าง"). Their example: ใบไผ่'s bai.phf.
RIBBON = ('<h3>ริบบอน (class <code>ribbon</code>)</h3>'
          '<figure><img class="shot" src="img/phai-ribbon.png" alt="ริบบอนบนฟอร์ม Phai OS ในหน้าออกแบบของ Phai Studio" width="760">'
          '<figcaption>ริบบอนแบบโปรแกรมเอกสาร วาดในหน้าออกแบบเหมือนตอนรัน</figcaption></figure>'
          '<p>วางแผง (Panel) บนฟอร์ม Phai OS เลือก Class เป็น <code>ribbon</code> แล้วเขียนทั้งริบบอนลงในช่อง <b>Text</b> ของแผง บรรทัดละอย่าง:</p><ul>'
          '<li><code>[หน้าแรก]</code> แท็บ · <code>[ไฟล์ | file]</code> แท็บที่เปิดเมนู <code>file</code> ของโปรแกรม (ที่ของหน้า Backstage)</li>'
          '<li>บรรทัดไม่เยื้อง = กลุ่ม เช่น <code>แบบอักษร | font_more</code> (id หลัง | คือลูกศรที่มุมกลุ่ม)</li>'
          '<li>บรรทัดเยื้อง = คำสั่ง <code>ชนิด id | คำ | ไอคอน</code> ชนิดคือ <code>big</code> (ไอคอนใหญ่ คำข้างล่าง), <code>small</code> (ซ้อนได้สามแถว), '
          '<code>icon</code> (ไอคอนเปล่า คำเป็นป้ายเมื่อชี้), <code>box</code> (ช่องที่เปิดเมนู เช่นฟอนต์ ต่อด้วยความกว้าง), <code>check</code> (ติ๊ก), '
          '<code>gallery id | ก/ข/ค | กว้าง</code> (การ์ดสไตล์ให้เลือก)</li>'
          '<li>หลังชนิด <code>+</code> = ปุ่มแยก (ส่วนหลักทำคำสั่ง ลูกศรเปิดเมนู) · <code>*</code> = ทั้งปุ่มเปิดเมนู · หลายคำสั่งในแถวเดียวคั่นด้วย <code>;</code> · บรรทัด <code>-</code> ขึ้นคอลัมน์ใหม่</li>'
          '<li>ชื่อปุ่มใหญ่ขึ้นบรรทัดสองตรงที่เว้นวรรค (<code>ตัวแบ่ง หน้า</code>) ไม่ตัดกลางคำไทยด้วยการเดา</li>'
          '<li><code>^H</code> ท้ายแท็บหรือคำสั่ง คือตัวอักษรบอกแป้น (กด Alt แล้วพิมพ์ตัวนั้น แบบ KeyTips) ไม่ใส่ก็ได้ตัวอักษรจาก id เอง</li>'
          '<li><code>[เค้าโครงตาราง | context:table]</code> แท็บตามบริบท ซ่อนจนโปรแกรมบอกให้แสดง (เคอร์เซอร์อยู่ในตาราง)</li></ul>'
          + pre('''
[ไฟล์ | file | ^F]
[หน้าแรก | ^H]
คลิปบอร์ด
  big+ paste | วาง | paste | ^V
  small cut | ตัด | cut | ^X
  small copy | คัดลอก | copy | ^C
แบบอักษร | font_more
  box font_name | TH Sarabun New | 150 ; box font_size | 16 | 46
  icon bold | ตัวหนา | bold | ^1 ; icon italic | ตัวเอียง | italic | ^2 ; icon+ underline | ขีดเส้นใต้ | underline
สไตล์ | styles_more
  gallery style | ปกติ/หัวเรื่อง 1/หัวเรื่อง 2/ชื่อเรื่อง | 370
[แทรก | ^N]
หน้า
  big blank_page | หน้าว่าง | blank-page
  big page_break | ตัวแบ่ง หน้า | page-break
''')
          + '<p>ไอคอนสี 147 ตัวเป็นชุดของ Phai Studio เอง (<code>crates/phai-surface/ribbon-icons</code>) ใช้ชื่อไฟล์เป็นชื่อไอคอน เช่น <code>paste</code> <code>bold</code> <code>table</code> '
            'หน้าต่างแคบลง การ์ดสไตล์หดก่อน แล้วกลุ่มจากขวาพับเป็นปุ่มเดียวที่เปิดเมนูของกลุ่ม</p>'
          '<p>ในโค้ด โปรแกรมบอกสถานะผ่าน <code>live.ribbons["ribbon"]</code>: <code>on</code> ปุ่มที่กดค้าง (ตัวหนาตรงเคอร์เซอร์), '
          '<code>off</code> ปุ่มที่ใช้ไม่ได้ตอนนี้, <code>boxes</code> คำในช่อง (ฟอนต์ตรงเคอร์เซอร์), <code>chosen</code> การ์ดที่เลือก แล้วส่งการคลิกให้ฟอร์ม:</p>'
          + pre('''
match FORM.press_ribbon(area, &mut live, x, y) {
    Some(RibbonPress::Command(id)) => self.command(&id),           // การ์ดสไตล์ส่ง "style:2"
    Some(RibbonPress::Menu(id, at)) => self.open_menu(&id, at),     // เปิดเมนู id ใต้ปุ่ม
    Some(RibbonPress::More(id)) => self.open_dialog(&id),           // ลูกศรมุมกลุ่ม
    Some(RibbonPress::Shown) => {}                                  // เปลี่ยนแท็บแล้ว วาดใหม่
    None => {}                                                      // ไม่ได้คลิกที่ริบบอน
}
''')
          + '<p class="muted">อ่านละเอียดทุกข้อ (แท็บตามบริบท KeyTips รูปในการ์ด) ที่ <code>docs/phaiform.md</code> หัวข้อ "ริบบอน" · ตัวอย่างเต็ม: ใบไผ่ของ Phai Office</p>')

BACKSTAGE = ('<h3>หน้าไฟล์ (class <code>backstage</code>)</h3>'
             '<p>แผงเต็มหน้าต่าง ซ่อนไว้จนกดแท็บ <b>ไฟล์</b> ของริบบอน ช่อง Text บอกแถบข้าง บรรทัดละรายการ <code>id | คำ | ไอคอน</code> '
             '<code>-</code> เส้นคั่นกลุ่ม <code>&gt;</code> รายการที่ตามมาไปอยู่ล่างสุด ลูกศรกลับอยู่บนสุดเสมอ '
             'id <code>home</code> <code>new</code> <code>open</code> <code>info</code> เป็นหน้าที่มันวาดเอง (สร้างจากแม่แบบ, ไฟล์ล่าสุด/รายการโปรดพร้อมช่องค้นหาแบบไทย, ปักหมุด, '
             'ไฟล์ที่หายไปจางพร้อม ×, ข้อมูลของเอกสาร) id อื่นเป็นคำสั่งของโปรแกรม</p>'
             + pre('''
home | หน้าแรก | home
new | สร้าง | file-new
open | เปิด | file-open
-
info | ข้อมูล
save | บันทึก
save_as | บันทึกเป็น
print | พิมพ์
>
options | ตัวเลือก
''')
             + '<p>ในโค้ด: <code>FORM.open_backstage(&amp;mut live, "backstage")</code> เปิด (ซ่อนทุกอย่างที่เหลือ คลิกไม่ทะลุ) และ <code>close_backstage</code> ปิด '
               'ใส่ไฟล์ล่าสุดและแม่แบบที่ <code>live.backstages["backstage"]</code> (<code>files</code>, <code>templates</code>, <code>info</code>, <code>note</code>) '
               'คลิกส่งให้ <code>FORM.press_backstage</code> ได้คืน <code>Back</code>, <code>Command(id)</code>, <code>OpenFile(path)</code>, <code>Template(i)</code>, '
               '<code>Browse</code>, <code>Pinned(path, ปัก)</code>, <code>Forgot(path)</code> ส่วนแป้นพิมพ์ส่งให้ <code>FORM.backstage_key</code></p>'
             '<p><b>หน้าของโปรแกรมเอง</b> (แบบหน้าพิมพ์): ใส่ <code>Sheet</code> ด้วย <code>set_sheet</code> ให้รายการ id นั้น หน้าเรียงชิ้นจากบนลงล่าง - '
             '<code>Piece::heading</code>, <code>words</code>, <code>big</code> (ปุ่มใหญ่), <code>number</code> (ช่องตัวเลขมีลูกศร พิมพ์เลขไทยได้), <code>text</code>, '
             '<code>pick</code> (แถวไอคอนสีสองบรรทัดที่เปิดเมนู), <code>link</code> และตัวอย่างหน้ากระดาษที่ซูมและเปลี่ยนหน้าได้ (<code>Preview</code>)</p>'
             '<p class="muted">อ่านละเอียดที่ <code>docs/phaiform.md</code> หัวข้อ "Backstage (หน้าไฟล์)"</p>')

# The rows a menu has more on Phai OS (phai-office's font menu, table grid; ปล้องไผ่'s cards and filters).
MENU_ROWS = ('<h3>แถวของเมนูบน Phai OS</h3><p>เมนูที่โปรแกรมเปิด (<code>live.menu</code>) มีแถวได้หลายแบบ นอกจากแถวคำธรรมดา:</p>' + rows([
    ('MenuItem::heading("ฟอนต์ของธีม")', 'หัวข้อเล็กจาง คลิกไม่ได้ ปุ่มลูกศรข้ามไป'),
    ('.face("Sarabun").sample("สวัสดี")', 'แถวที่เขียนด้วยฟอนต์ของมันเอง พร้อมคำตัวอย่างจางท้ายแถว (เมนูฟอนต์)'),
    ('.icon("print").detail("บรรทัดที่สอง")', 'แถวสองบรรทัดกับไอคอนสี'),
    ('MenuItem::cards(..)', 'แถวการ์ดรูปที่โปรแกรมวาดเอง (สไตล์ตาราง) การ์ดที่ใช้อยู่มีกรอบสีเน้น'),
    ('.stays()', 'เลือกแล้วเมนูไม่ปิด (ติ๊กค่าในตัวกรอง)'),
    ('MenuItem::grid("table_grid", "แทรกตาราง", 10, 8)', 'ตารางสี่เหลี่ยมให้เลือกขนาด คลิกแล้วได้ <code>table_grid:3x2</code>'),
]) + '<p>เมนูที่ยาวกว่าหน้าต่างถูกตัดให้พอดี มีลูกศรบนล่าง เลื่อนด้วยล้อหรือแป้นลูกศร Home End วาดเฉพาะแถวที่เห็น (ฟอนต์เป็นพันก็เร็ว) '
     'เมนูที่ไม่พอข้างล่างไปเปิดข้างบนได้ (<code>menu.above</code>)</p>')

# The asking window with pages (ใบไผ่'s Font, Paragraph, Page Setup windows).
DIALOG = ('<h2>บนฟอร์ม Phai OS</h2><h3>หน้าต่างถาม (Dialog) หลายหน้า</h3>'
          '<p>บนฟอร์ม Phai OS หน้าต่างถามคือ <code>live.dialog</code> นอกจากข้อความ ช่องพิมพ์หลายช่อง (<code>fields</code>) และกล่องติ๊ก (<code>ticks</code>; id แบบ <code>กลุ่ม=ค่า</code> เป็นตัวเลือกกลม) '
          'ยังทำหน้าต่างหลายหน้าแบบ "แบบอักษร" หรือ "ตั้งค่าหน้ากระดาษ" ได้:</p>'
          + pre('''
let d = Dialog::with_pages("ย่อหน้า", vec![
    DialogPage::new("การเยื้องและระยะห่าง")
        .row(vec![DialogPart::heading("ทั่วไป")])
        .row(vec![
            DialogPart::choice("align", "การจัดแนว", &["ชิดซ้าย", "กึ่งกลาง", "ชิดขวา"], Some(0)),
            DialogPart::number("left", "เยื้องซ้าย", 0.0, "ซม.", 0.5, 0.0, 10.0, 1),
        ]),
    DialogPage::new("การแบ่งบรรทัดและหน้า").row(vec![DialogPart::heading("การแบ่งหน้า")]),
], 520, "cancel", "ok");
live.dialog = Some(d);
''')
          + '<p>หน้าละแถบที่หัว (คลิก หรือ Ctrl+PageUp/PageDown) แต่ละแถวแบ่งความกว้างตาม <code>.weight(n)</code> ชิ้นที่มีคือ <code>heading</code>, <code>words</code>, '
            '<code>text</code>, <code>number</code> (มีลูกศร พิมพ์ "2 ซม." หรือ "1.5 นิ้ว" ได้), <code>choice</code>, <code>list</code> (รายการเปิดค้างที่พิมพ์ทับได้) และอื่นๆ '
            'อ่านค่าด้วย <code>text_of</code>, <code>number</code>, <code>ticked</code>, <code>chosen</code> โปรแกรมได้ <code>Program::dialog_changed(id)</code> เมื่อค่าเปลี่ยน '
            'และ <code>Program::dialog_closed(id, dialog)</code> เมื่อปิด</p>'
          '<p class="muted">อ่านละเอียดที่ <code>docs/phaiform.md</code> หัวข้อ "กล่องถาม"</p>')


PHAI = {
    'panel': rows([
        ('dock', 'dock แบบ Mac กลางล่างของแผง ไอคอนที่ชี้พองขึ้น จุดใต้โปรแกรมที่เปิดอยู่ โปรแกรมใส่ไอเท็มด้วย <code>live.docks</code>'),
        ('launcher', 'แผงโปรแกรมแบบ Start: ช่องค้นหา (ภาษาไทยไม่สนวรรณยุกต์ พิมพ์ผิดแป้นก็เจอ) ปักหมุด การ์ดกลุ่ม ปุ่มล็อก ออกจากระบบ ปิดเครื่อง (<code>live.launchers</code>)'),
        ('menubar', 'แถบเมนู ข้อความบรรทัดละเมนู <code>file | ไฟล์</code> - ปุ่ม <b>แถบเมนู</b> ในกล่องเครื่องมือทำแผงนี้ให้เองจากเมนูที่ออกแบบ '
                    'คำที่ขึ้นต้นด้วย <code>@</code> คือไอคอน และบรรทัด <code>&gt;</code> ส่งที่เหลือไปชิดขวา (ภาษา เสียง นาฬิกาไทย) เป็นแถบบนสุดของเดสก์ท็อป'),
        ('document', 'หน้าเอกสาร (กระดาษเป็นหน้าๆ) ของโปรแกรมแบบ Phai Office'),
        ('card', 'การ์ดแก้ว'), ('group', 'กลุ่มของหน้าตั้งค่า'), ('chips', 'แถบที่คั่นหน้า (โปรแกรมใส่ชิปเอง)'),
        ('line', 'เส้นแบ่งบางๆ'), ('field', 'แคปซูลหลังช่อง address และปุ่มข้างๆ'), ('bar', 'แถบใต้แท็บ สีเดียวกับแท็บที่เลือก'), ('frame', 'สีข้างแท็บ'),
    ] + RIBBON_ROWS) + (RIBBON + BACKSTAGE if RIBBON_READY else ''),
    'checkbox': rows([('switch', 'สวิตช์เลื่อนเปิดปิด (ไม่ใส่ = ช่องติ๊กกับข้อความ)')]),
    'combo': rows([('segmented', 'ตัวเลือกเรียงในแคปซูลเดียว คลิกแล้วเลือกทันที (เช่น องศา / เรเดียน)')]),
    'button': rows([
        ('primary', 'ปุ่มหลัก หยดน้ำมีสีมรกต'), ('choice', 'ปุ่มหนึ่งในหลายตัวเลือก ตัวที่เลือกสว่าง'),
        ('flat', 'ไม่มีแคปซูลจนกว่าจะชี้'), ('quiet', 'ปุ่มเบา ขอบจาง (ปุ่มวิทยาศาสตร์ของเครื่องคิดเลข)'),
        ('nav', 'แถวเลือกหน้าในแถบด้านข้าง มีแคปซูลเลื่อนไปที่หน้าที่เลือก ใส่ไอคอนที่ช่อง Image'),
    ]) + '<p>ปุ่มทุกปุ่ม (ไม่ใช่ <code>flat</code>) เป็นหยดน้ำใส สูงไม่เกิน 30 ปุ่มที่สูงกว่า 44 (ปุ่มเครื่องคิดเลข) เต็มที่ของมัน</p>',
    'label': rows([('heading', 'หัวเรื่องตัวใหญ่'), ('section', 'หัวข้อเล็กของกลุ่มตั้งค่า'), ('dim', 'คำที่สำคัญน้อยกว่า'),
                   ('right', 'ชิดขวา'), ('center', 'กลาง'), ('float', 'ชิปลอยเหนือสิ่งที่โปรแกรมวาด แสดงเมื่อมีข้อความ')]),
    'edit': rows([('password', 'ช่องรหัสผ่าน มีปุ่มตาเปิดดู - ตั้ง <b>UseSystemPasswordChar</b> (password) แบบฟอร์ม Windows ก็ได้ผลเดียวกัน'),
                  ('address', 'ช่อง address แบบเว็บเบราว์เซอร์ คลิกแรกเลือกทั้งหมด วางบนแผง class <code>field</code>')]),
    'list': rows([('compact', 'แถวบาง ช่องของแถวอยู่ด้านขวา เมนู "…" ของแถว (แบบหน้า Installed apps)')]),
    'listbox': rows([('compact', 'แถวบาง ช่องของแถวอยู่ด้านขวา เมนู "…" ของแถว')]),
    'picture': rows([('tile tile-blue', 'ไอคอนขาวบนแผ่นสี (green blue violet orange pink teal red indigo gray slate) แบบหน้าตั้งค่าของมือถือ')]),
    'group': '<p>กล่องกลุ่มบนฟอร์ม Phai OS เป็น<b>กลุ่มของหน้าตั้งค่า</b>เอง (class <code>group</code>) หรือเลือก <code>card</code></p>',
    'menubar': '<p>บนฟอร์ม Phai OS ปุ่มนี้ทำแผง class <code>menubar</code> ด้านบนให้ และเปลี่ยนตามเมนูที่ออกแบบ (คำที่แสดงแก้ในข้อความของแผงได้ <code>file | ไฟล์</code>) '
               'ชื่อที่ไม่ใช่เมนู เช่น <code>start</code> ของแถบบนสุด และด้านขวาหลัง <code>&gt;</code> คงอยู่</p>' + MENU_ROWS,
    'contextmenu': '<p>บนฟอร์ม Phai OS เมนูคลิกขวาเป็นเมนูแบบเดียวกับเมนูของแถบเมนู โปรแกรมเปิดด้วย <code>live.menu</code></p>' + MENU_ROWS,
    'toolbar': '<p>บนฟอร์ม Phai OS แถบเครื่องมือเดิมนี้เป็น<b>แถวปุ่มไอคอน</b> (ปุ่ม class <code>flat</code>) ใต้แถบเมนู ปุ่มละรายการ '
               'กดแล้วเรียก method เดียวกับบนฟอร์ม Windows เส้นคั่นเป็นช่องว่างเล็กๆ รายการที่ปิด (Enabled = False) กดไม่ได้ '
               'ไอคอนใช้ชื่อเดียวกัน (SAVE เป็น <code>save</code> ของ Phai) ไม่ต้องวางปุ่มเอง: แก้ที่ปุ่ม <b>แถบเครื่องมือ</b> ในกล่องเครื่องมือเหมือนฟอร์ม Windows</p>',
}
