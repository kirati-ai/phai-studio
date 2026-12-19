<p align="center"><img src="docs/images/logo.svg" width="72" alt=""></p>

<h1 align="center">สตูดิโอไผ่ · Phai Studio</h1>

<p align="center">
ออกแบบโปรแกรม Windows ด้วย Rust แบบลากวาง · ภาษาไทยมาก่อน · ใช้ฟรี ดูซอร์สโค้ดได้<br>
Design Windows programs in Rust by drag and drop · Thai first · free to use, its source open to read
</p>

<p align="center">
<b>รุ่นล่าสุด / Latest: v0.2.29</b> (19 ธ.ค. 2569 · 2026-12-19)<br>
<a href="https://github.com/kirati-ai/phai-studio/releases/latest">ดาวน์โหลด / Download</a> ·
<a href="https://phai-studio.monrak.net">phai-studio.monrak.net</a> ·
<a href="#whats-new">มีอะไรใหม่ / What's new</a>
</p>

![Phai Studio](docs/images/studio.png)

---

## ภาษาไทย

Phai Studio (ไผ่ สตูดิโอ) คือเครื่องมือสร้างโปรแกรม Windows ด้วยภาษา Rust: ลาก control ลงฟอร์ม
ตั้งค่าในช่อง Properties ดับเบิลคลิกเพื่อเขียนโค้ด แล้วกด F5 ก็ได้โปรแกรม Win32 แท้ ตัวเล็ก ไม่ต้องมี
runtime อื่น แสดงภาษาไทยถูกต้อง Phai Studio เองก็สร้างด้วยของที่มันสร้าง

เป็นส่วนหนึ่งของ **Phai (ไผ่)** - ไผ่ดิจิทัลที่ให้เป็นวิทยาทาน: ทำงานได้โดยไม่ต้องต่อเน็ต ข้อมูลอยู่ในเครื่องของเรา
ใช้ได้บนเครื่องเก่า และไม่พึ่งบริการของใครที่วันหนึ่งอาจหายไป

### ทำอะไรได้

- **ออกแบบฟอร์ม** - กล่องเครื่องมือกว่า 40 ชนิด ลากวาง ย่อขยาย จัดแนว เลือกหลายตัว ตัด/คัดลอก/วาง
  Undo, เมนูและแถบเครื่องมือออกแบบบนฟอร์ม, แม่แบบฟอร์มสำเร็จรูป, นำเข้าฟอร์มที่ทำด้วย C# / VB.NET (`.Designer.cs`)
- **โค้ด** - บันทึกฟอร์มแล้วได้ `<ฟอร์ม>_ui.rs` (Phai Studio เขียนให้ ห้ามแก้เอง) และ `<ฟอร์ม>.rs` ที่เป็นโค้ดของเรา
  ตัวแก้โค้ดในตัว มีสี เติมคำ คำอธิบายเมื่อชี้ ไปยังนิยาม (ผ่าน rust-analyzer) เคอร์เซอร์ข้ามสระและวรรณยุกต์ไทยถูก
- **Build, Run, Debug** - กด F5 เริ่มโปรแกรมในราว 1 วินาที, ตั้ง breakpoint ดูตัวแปร, รันเทสต์จากปุ่ม ▶ ข้างฟังก์ชัน,
  Git ในตัว
- **ข้อมูล** - ผูกตาราง (Grid) กับฐานข้อมูล MySQL / MariaDB / PostgreSQL หรือไฟล์ฐานข้อมูลที่เปิดด้วย phai-sql
  (เครื่องยนต์ฐานข้อมูลของ Phai เอง) ตารางกรองแบบ Excel จัดกลุ่ม ผลรวม แบ่งหน้า ส่งออก Excel / PDF
- **กราฟและรายงาน** - กราฟแท่ง เส้น พื้นที่ วงกลม โดนัท แท่งเทียน ข้อมูลสดได้, ออกแบบรายงานเพื่อพิมพ์
- **ธีมคือ CSS** - ใส่ `theme.css` ในโปรเจกต์แล้วทุก control ตามหมด มีโหมดสว่าง/มืด และตัวแก้ธีม
- **ไทยและอังกฤษในตัว** - ข้อความทุกคำมีคำแปล เทสต์ของโปรเจกต์บอกคำที่ยังไม่มีภาษาไทย
- **เว็บและมือถือ** - โปรแกรมเดียวกัน build เป็นหน้าเว็บ (WebAssembly) ติดตั้งเป็นแอปบน Android / iOS ได้
- **แจกโปรแกรม** - Publish ทำตัวติดตั้ง (setup.exe) ให้ พร้อมไอคอนและชนิดไฟล์ของโปรแกรม
- **ผู้ช่วย AI** และ **คู่มือภาษาไทย** ที่เปิดได้โดยไม่ต้องต่อเน็ต (กด F1) พร้อมบทเรียน Rust สำหรับคนเริ่มจากศูนย์

### เริ่มใช้

1. ดาวน์โหลดจาก [หน้ารุ่นล่าสุด](https://github.com/kirati-ai/phai-studio/releases/latest)
   (Phai Studio build โปรแกรมด้วย Rust: เครื่องที่ยังไม่มี ตัวติดตั้งติดตั้ง Rust ให้ก่อน โดยดาวน์โหลดจาก rust-lang.org ตอนติดตั้ง):
   - Windows: `PhaiStudio-0.2.29-setup.exe` ติดตั้งให้ผู้ใช้คนเดียว ไม่ต้องใช้สิทธิ์ผู้ดูแลระบบ; Rust บน Windows ต้องใช้ตัว link
     ของ Microsoft ถ้าเครื่องยังไม่มี ตัวติดตั้งติ๊ก "Microsoft C++ Build Tools" ไว้ให้ (ดาวน์โหลดจาก Microsoft เอง)
   - Linux (x86-64, ARM64): `phai-studio-0.2.29-linux-x86_64.tar.gz` หรือ `phai-studio-0.2.29-linux-aarch64.tar.gz` แตกไฟล์แล้ว `sh install.sh`: ติดตั้ง Rust ก่อน
     (root: ของ distro เช่น `apk add rust cargo`, ไม่ใช่ root: rustup ในโฮมของเรา) แล้วจึงติดตั้ง Studio ลงเมนู
     ถอนด้วย `sh ~/.local/share/phai-studio/install.sh --uninstall`
2. เปิด Phai Studio แล้วเลือก **ไฟล์ > โปรเจกต์ใหม่** ได้โปรแกรมที่ build ได้ทันที กด F5

ตัวติดตั้งยังไม่ได้เซ็นโค้ด Windows SmartScreen อาจถามก่อน: กด "ข้อมูลเพิ่มเติม" > "เรียกใช้"

---

## English

Phai Studio makes Windows programs in Rust: drag controls onto a form, set them in Properties,
double-click for their code, press F5 - and get a real Win32 program, small, needing no other
runtime, Thai and every script drawn right. Phai Studio itself is made with what it makes.

It is part of **Phai** (ไผ่, bamboo): digital bamboo, given freely - working offline, keeping data on
your own machine, running on old hardware, depending on no one's service that could vanish.

### What it does

- **Form design** - a toolbox of over 40 controls; drag, size, align, multi-select, cut / copy /
  paste, undo; menus and toolbars designed on the form; ready-made form templates; forms made in
  C# / VB.NET (`.Designer.cs`) imported.
- **Code** - saving a form writes `<form>_ui.rs` (Phai Studio's, never edited by hand) and
  `<form>.rs`, which is yours. A code editor of its own: colours, completion, hover, Go To
  Definition (rust-analyzer), a caret that steps over Thai vowels and tone marks as one letter.
- **Build, run, debug** - F5 starts the program in about a second; breakpoints and variables;
  tests run from the ▶ beside them; Git built in.
- **Data** - a Grid bound to MySQL / MariaDB / PostgreSQL, or to database files opened by phai-sql
  (Phai's own database engine); Excel-style filters, groups, totals, pages, export to Excel / PDF.
- **Charts and reports** - columns, bars, lines, areas, pie, doughnut, candlesticks, live data; a
  report designer for printing.
- **Themes are CSS** - drop a `theme.css` into the project and every control follows; light and
  dark; a theme editor.
- **Thai and English built in** - every sentence has its translation; the project's test names any
  without Thai.
- **Web and phone** - the same program built for the browser (WebAssembly), installable as an app
  on Android and iOS.
- **Handing it out** - Publish makes a setup.exe with the program's icon and file types.
- **An AI assistant**, and a **Thai guide** that works offline (F1), with Rust lessons for people
  starting from nothing.

### Getting started

1. Download from the [latest release](https://github.com/kirati-ai/phai-studio/releases/latest)
   (Phai Studio builds your programs with Rust: on a computer without it, the installer installs Rust first,
   downloaded from rust-lang.org as it installs):
   - Windows: `PhaiStudio-0.2.29-setup.exe`. It installs for you alone and needs no administrator. Rust on Windows
     needs Microsoft's linker: when it is missing, the setup ticks "Microsoft C++ Build Tools" (fetched from Microsoft).
   - Linux (x86-64, ARM64): `phai-studio-0.2.29-linux-x86_64.tar.gz` or `phai-studio-0.2.29-linux-aarch64.tar.gz`. Unpack it and run `sh install.sh`: Rust first (as root
     the distribution's, such as `apk add rust cargo`; otherwise rustup in your home), then Phai Studio and its menu
     entry. Remove it with `sh ~/.local/share/phai-studio/install.sh --uninstall`.
2. Open Phai Studio, **File > New Project**: a program that builds as it is. Press F5.

The setup is not code-signed yet, so Windows SmartScreen may ask first: More info > Run anyway
([why](docs/code-signing-policy.md)).

---

## ภาพตัวอย่าง / Pictures

| | |
|---|---|
| ![Charts](docs/images/charts.png) | ![A Grid with totals](docs/images/grid.png) |
| กราฟทุกแบบ ชี้เมาส์แล้วเห็นค่า · every chart, the values under the mouse | ตาราง กรอง เรียง ผลรวม · a Grid with filters, sorting and totals |
| ![A theme from one CSS file](docs/images/css-theme.png) | ![A program in Thai](docs/images/program-thai.png) |
| ธีมจากไฟล์ CSS ไฟล์เดียว · a theme from one CSS file | โปรแกรมที่สร้าง แสดงภาษาไทย · a program it made, in Thai |

```css
@import "phai:light";                 /* the standard theme, or "phai:dark" */
:root  { --accent: #c2410c; }          /* everything that used the accent follows */
button { border-radius: 10px; }
#save  { font-weight: 600; }
```

---

<a id="whats-new"></a>

## มีอะไรใหม่ / What's new

**v0.2.29** (2026-12-19)
- หน้าต่างโปรเจกต์ใหม่: แม่แบบทุกตัวมีภาพของตัวเอง มีเส้นขอบและเงา เว็บไซต์ไผ่และเว็บฟอร์มไผ่ก็มีแล้ว และหัวข้อกลุ่มอ่านได้ในธีมมืด / New Project: every template has its own picture with a border and a shadow, Phai websites and web forms too, and the group headings can be read in a dark theme
- เครื่องมือ > PHS Converter (เดิมชื่อ แปลงเว็บ PHP) ถ้าเครื่องยังไม่มี phs จะบอกที่ดาวน์โหลด / Tools > PHS Converter (it was Convert a PHP Site); without phs on the computer it says where to download it
- บน Linux: แถว Output เต็มความสูง และโปรแกรมที่ทำด้วย Studio ขึ้นไอคอนและชื่อของตัวเองในแถบโปรแกรม / On Linux: the Output row has its full height, and programs made with Studio show their own icon and name in the dock
- SplitContainer มี FixedPanel: เลือกได้ว่าช่องไหนคงขนาดเมื่อย่อขยายหน้าต่าง / SplitContainer has FixedPanel: choose which side keeps its size as the window is resized
- รหัสผ่านของการเชื่อมต่อฐานข้อมูลที่บันทึกไว้ ถูกผนึกด้วยที่เก็บความลับของระบบ ทั้ง Windows และ Linux / Passwords of saved database connections are sealed by the system's keeper of secrets, on Windows and Linux
- phai-image และ phai-gzip อ่านรูปและไฟล์บีบอัดเร็วขึ้น และเขียน Brotli ได้ / phai-image and phai-gzip read pictures and compressed files faster, and write Brotli
- ใบอนุญาตไผ่ 1.1: ใช้ฟรี อ่านและเรียนจากซอร์สได้ การแก้ตัว Studio แล้ว build แจกต้องได้รับอนุญาต ส่วนโปรแกรมที่สร้างด้วย Studio เป็นของคนสร้างเหมือนเดิม / Phai License 1.1: free to use, the source open to read and learn from; building and giving out a changed Studio needs permission, and what you make with Studio is yours as before

**v0.2.28** (2026-12-18)
- สตูดิโอไผ่ทำงานบน Linux: หน้าต่างหลัก ตัวออกแบบฟอร์ม ตัวแก้โค้ด และหน้าต่างทั้งหมดเป็นฟอร์มเดียวกันทั้ง Windows และ Linux / Phai Studio on Linux: the main window, the Form Designer, the code editor and every window are the same forms on Windows and Linux
- ดาวน์โหลดสำหรับ Linux x86-64 และ ARM64; ตัวติดตั้งติดตั้ง Rust ให้ก่อนเมื่อยังไม่มี / downloads for Linux x86-64 and ARM64; the installers install Rust first when it is missing
- build ใหม่ทับ build เก่า และ build แบบ debug เก็บแค่เลขบรรทัด: target เล็กลงราวครึ่ง (F5 ยังเห็นตัวแปร) / a new build takes the old one's place, and debug builds keep line numbers only: target about half the size (F5 still shows variables)
- phai-image อ่าน AVIF, HEIC, DNG และจัดสีตาม ICC ด้วยตัวถอด AV1 และ HEVC ของไผ่เอง / phai-image reads AVIF, HEIC, DNG and manages colour by ICC, with Phai's own AV1 and HEVC decoders
- phai-javascript: Temporal, Intl, โมดูล · phai-layout: ตาราง ruby ยัติภังค์ anchor positioning / phai-javascript: Temporal, Intl, modules · phai-layout: tables, ruby, hyphenation, anchor positioning
- ใบอนุญาตไผ่ 1.0 ฉบับเดียวทุกโปรเจกต์ / one Phai License 1.0 for every project

**v0.2.27** (2026-12-16)
- กล่องเครื่องมือมีแท็บ Surface และ 3D บนฟอร์มของ Phai OS: ริบบอน Backstage แถบโปรแกรม การ์ด สวิตช์ ไม้บรรทัด และอื่น ๆ ลากลงฟอร์มแล้วได้หน้าตาพร้อมใช้ เพิ่มหน้าใน Backstage และหน้าต่างตั้งค่าได้ด้วยคลิกเดียว / the Toolbox's Surface and 3D tab on Phai OS forms: ribbon, Backstage, app dock, card, switch, ruler and more, each dropped with its look; a Backstage page or a settings window in one click
- phai-layout เครื่องจัดหน้าแบบ CSS ของไผ่ (flex, grid, subgrid, float, การจัดบรรทัด การแบ่งหน้า) และ phai-javascript เครื่องรัน JavaScript ที่เขียนจากสเปก / phai-layout, Phai's CSS layout engine (flex, grid, subgrid, floats, inline layout, pages and columns), and phai-javascript, a JavaScript engine written from the specification
- phai-image อ่านและเขียนรูปเอง (PNG, JPEG XR) PictureBox ไม่ต้องพึ่ง Windows แล้ว / phai-image reads and writes pictures itself (PNG, JPEG XR): PictureBox no longer leans on Windows
- เว็บไซต์ภาษาไผ่ (PHS): โปรเจกต์ใหม่แบบเว็บไซต์ไผ่ เว็บฟอร์มไผ่ และ Tools > Convert a PHP Site / websites in ภาษาไผ่ (PHS): a new Phai website project, Phai web forms, and Tools > Convert a PHP Site
- phai-ui บน Windows: วางรูปและไฟล์จากคลิปบอร์ด ลากออกนอกโปรแกรม ปากกา จอคอนทราสต์สูง เปิดทีละหน้าต่าง และปุ่มสื่อ / phai-ui on Windows: pictures and files on the clipboard, drag out, pen, high contrast, one copy at a time, media keys
- ฟอร์มที่สูงกว่าหน้าต่างเลื่อนได้เหมือนหน้าเว็บ ทุกช่องข้อความใช้ปุ่มลัดแบบ Windows / a form taller than its window scrolls as a web page; Windows' keys in every text box

**v0.2.26** (2026-12-12)
- phai-ui ทำงานทั้งบน Windows และ Linux: หน้าต่างและ event ชั้นเดียวสำหรับทุกโปรแกรม Build > Platform เลือก Windows, Linux (x86-64), Linux (ARM64) ได้ / phai-ui on Windows and Linux: one layer of windows and events for every program; Build > Platform offers Windows, Linux (x86-64) and Linux (ARM64)
- ชื่อไทยขึ้นก่อน: สตูดิโอไผ่ · Phai Studio / the Thai name first: สตูดิโอไผ่ · Phai Studio
- ตารางแบบสเปรดชีต ริบบอนที่มีแท็บตามบริบทและ KeyTips หน้า File แบบ Backstage บานงาน (task pane) หน้าต่างโต้ตอบหลายหน้าที่ออกแบบในฟอร์ม / a spreadsheet grid, a ribbon with contextual tabs and KeyTips, a Backstage File page, task panes, dialogs of pages designed in the form
- รายการทำได้มากขึ้น (ต้นไม้ ช่องติ๊ก รูปคน แท็ก เครื่องหมาย ปุ่มที่ขึ้นเมื่อชี้) treemap และกราฟบนฟอร์มของ Phai OS / richer lists (trees, tick boxes, faces, tags, marks, tools on hover), a treemap, and charts on Phai OS forms
- เลิกทำ/ทำซ้ำในทุกกล่องข้อความ ซูมข้อความ คำแนะนำ (tip) และ Project > Icons วาดไอคอนของโปรเจกต์ / undo and redo in every text box, text zoom, tips, and Project > Icons to draw a project's icons
- ฟอร์มของ Phai OS หลายภาษา หน้าตาที่ผู้ใช้ตั้งเอง และหน้าจอของ Phai Desktop ออกแบบใน Studio ทั้งหมด / Phai OS forms in several languages, a look of the person's own, and Phai Desktop's screens all designed in Studio
- phai-data เลือก server ตามชื่อ (MariaDB, Phai SQL, TiDB, CockroachDB...) และไม่ยอมต่อถ้าไม่ตรง เมาส์รูปรอด้วย busy() / phai-data chooses a server by name (MariaDB, Phai SQL, TiDB, CockroachDB...) and refuses one that is not it; a wait cursor with busy()
- แก้: label กระพริบเมื่อคำเปลี่ยน ชื่อบน chip ถูกตัด / fixed: a label flickering when its words change, names cut on chips

**v0.2.25** (2026-12-07)
- คลังธีม 10 ชุด แต่ละชุดมีโหมดมืด เปลี่ยนทั้งโปรเจกต์ด้วย @import บรรทัดเดียว ธีมตามโหมดสว่าง/มืด/คอนทราสต์สูงของเครื่อง / a Theme Gallery of 10 themes, each with its dark mode, one @import line for the whole project; themes follow the computer's light, dark or high-contrast mode
- Theme Editor ดูตัวอย่างบน Windows, Phai OS และเว็บพร้อมกัน / the Theme Editor previews on Windows, Phai OS and the web at once
- ป่าไผ่เป็นพื้นหลังหน้าต่าง กระจกฝ้า กระจกเงา แสงที่ขอบตามเมาส์ ด้วย CSS (grove(), backdrop-filter) การ์ดจอวาดเมื่อมี / the bamboo grove as a window's backdrop, frosted and mirror glass, a rim of light following the pointer, in CSS (grove(), backdrop-filter), drawn by the graphics card when there is one
- กราฟครบชุด: ทุกค่าใน Properties ซูม เลื่อน เส้นเล็ง บันทึก PNG/SVG/CSV พิมพ์ เหตุการณ์ของกราฟ กราฟลม / the Chart in full: every setting in Properties, zoom, pan, crosshair, save as PNG/SVG/CSV, print, chart events, wind charts
- ฐานข้อมูลผ่าน SSH ทุกชนิด และ Phai Tunnel: MySQL ผ่านไฟล์ PHP ไฟล์เดียวบนเว็บโฮสต์ / every database through SSH, and Phai Tunnel: MySQL through one PHP file on a web host
- ฟอร์มของ Phai OS: ริบบอนพร้อมไอคอนสี 147 ตัว เมนูฟอนต์ ตัวอักษรตามขนาดของเครื่อง สวิตช์ แถบเลื่อน รายการแบบตัวจัดการไฟล์ หน้าตาจาก CSS / Phai OS forms: a ribbon with 147 colour icons, a font menu, text at the computer's size, switches, sliders, a file manager's list, every look from CSS
- phai-studio check ตรวจทุกโปรเจกต์ใน workspace / phai-studio check looks over every project of a workspace
- แก้ชื่อคอลัมน์ที่มองไม่เห็นบนธีมมืด / fixed a list's column names unseen on a dark theme

**v0.2.24** (2026-12-06)
- หน้าเว็บในโปรแกรมวาดด้วยเครื่องยนต์เว็บของไผ่เอง (Phai Web Runtime) ติดตั้งครั้งเดียวใช้ทุกโปรแกรม control browser เดิมไม่ต้องแก้ Publish พกตัวติดตั้งไปให้ (ทดสอบบน Windows แล้ว ตัวติดตั้งของ runtime จะแจกตามมา) / web pages in a program drawn by Phai's own web engine (Phai Web Runtime), installed once for every program; the browser control works unchanged and Publish carries its setup (tried on Windows; the runtime's setup will be offered later)
- Build > รันเป็นแอป: โปรแกรมแบบเว็บเปิดในหน้าต่างของตัวเอง / Build > Run as App: a web program in a window of its own
- เลขแบบไทย ๑ ๒ ๓, ก ข ค, โรมัน ฯลฯ ตาม CSS Counter Styles ในรายงาน `{page:thai}` (crate phai-counter) / Thai numbers ๑ ๒ ๓, ก ข ค, roman and more, as CSS Counter Styles defines them, in reports `{page:thai}` (crate phai-counter)
- ฟอร์มของ Phai OS: dock พองเมื่อชี้ หน้าต่างไหลเข้าไอคอน combo รายการแถวบางมีคอลัมน์และเมนู "…" ปุ่มตัวเลือก ลูกตาในช่องรหัสผ่าน ชุด cursor ของโปรเจกต์ ไม่มีตัวหนา / Phai OS forms: a dock that swells under the pointer, windows pouring into their icon, combos, thin rows with columns and a "…" menu, choice buttons, an eye in password boxes, a project's cursors, no bold
- แก้ตัวติดตั้ง: โปรเจกต์ที่มีกราฟ build ไม่ผ่าน / installer fixed: a project with a chart did not build

**v0.2.23** (2026-12-05)
- Phai Studio เป็นสีน้ำเงิน (หน้าต่าง โลโก้ ไอคอน) ต่างจากโปรแกรมที่สร้างซึ่งยังเป็นสีเขียว ฟอร์มที่ออกแบบแสดงตามธีมของโปรเจกต์ / Phai Studio in blue (windows, logo, icons), apart from the green programs it makes; the form being designed shows its project's theme
- phai-ui: ธีมต่อหน้าต่าง / a theme for one window (theme::set_for_window)

**v0.2.22** (2026-12-05)
- ออกแบบหน้าจอของ Phai OS ใน Studio (ฟอร์ม platform = "phai" วาดเป็นแก้วหยดน้ำ: ปุ่ม ช่องพิมพ์ไทย แท็บ เมนู รายการ หน้าเอกสาร รหัสผ่าน ธีม สองภาษา ไอคอน SVG) / design Phai OS's screens in Studio (platform = "phai" forms in water-drop glass: buttons, Thai text boxes, tabs, menus, lists, document pages, passwords, themes, two languages, SVG icons)
- โปรแกรมที่ทำด้วย Studio ตรวจหารุ่นใหม่ของตัวเองได้ ตัวติดตั้งให้เลือกชนิดไฟล์ที่เปิด / programs made with Studio check for their own updates; their installer lets people choose the files they open
- ไฟล์ฐานข้อมูลเปิดด้วย phai-sql เป็นหลัก / database files are opened by phai-sql by default

**v0.2.21** (2026-12-02)
- ปุ่มลัดเหมือน Visual Studio (F4 Properties, F7 โค้ด, Ctrl+F4 ปิด, Ctrl+Break ยกเลิก build, Ctrl+L ตัดบรรทัด ...) ดูตัวอย่างฟอร์มย้ายไป Ctrl+Shift+F4 / shortcuts as Visual Studio's (F4 Properties, F7 code, Ctrl+F4 close, Ctrl+Break cancels a build, Ctrl+L cuts the line ...); Preview moved to Ctrl+Shift+F4

**v0.2.20** (2026-12-02)
- ย้ายแถบเครื่องมือง่ายขึ้น: ที่จับกว้างขึ้นทุกขนาดจอ ลากขึ้นไปข้างแถบอื่น สลับในแถว หรือแยกเป็นแถวใหม่ได้ / toolbars easy to move: a wider grip at any screen scale; drag a bar up beside another, along its row, or onto a row of its own

**v0.2.19** (2026-12-02)
- ตาราง (Grid) 100,000 แถวใส่ข้อมูลในราว 0.25 วินาที เรียงหรือค้นในไม่ถึง 1 วินาที / a Grid takes 100,000 rows in about 0.25 s, sorts or finds in under 1 s
- ตัวแก้โค้ดพิมพ์ในไฟล์ 100,000 บรรทัดได้ลื่น (13-20 ms ต่อตัวอักษร) / the code editor types smoothly in a 100,000-line file (13-20 ms a key)
- กราฟบนเว็บและมือถือ / charts on the web and phones
- ไฟล์ฐานข้อมูลใน Server Explorer เปิดด้วย phai-sql รวมไฟล์เข้ารหัส / Server Explorer's database files opened by phai-sql, encrypted ones too
- เส้นตารางในธีมมืดไม่สว่างจ้าแล้ว / grid lines no longer glare in the dark theme

**v0.2.18** (2026-12-01) - workspace (.phw): ทุก project กางดูไฟล์ได้ / every project in a workspace opens out to its files.

**v0.2.17** (2026-12-01) - ไฟล์ project (.phj) และ workspace (.phw), ตารางแบ่งหน้า, กล่องข้อความเป็นตัวแก้โค้ด,
แท็บไม่มีแถบ, สีจากธีม `var(--name)` / project files and workspaces, a Grid in pages, a text box as a code editor,
tabs without their strip, colours from the theme.

**v0.2.16** (2026-11-25) - กราฟใน Toolbox, โปรแกรมที่แจกไม่มีชื่อโฟลเดอร์ในเครื่อง, ดูพื้นที่ของงาน build /
a Chart in the Toolbox, programs that do not name your folders, the disk space of builds.

ทุกรุ่น / every release: [Releases](https://github.com/kirati-ai/phai-studio/releases)

---

## สำหรับนักพัฒนา / For developers

Build from the source (Rust with the MSVC toolchain):

```
cargo run --release -p phai-studio
```

Make the setup: `cargo build --release -p phai-studio -p phai-setup`, then
`cargo run --release -p phai-setup --example make_installer` - it is written to
`dist/PhaiStudio-<version>-setup.exe` (quiet: `/S`, another folder: `/D=C:\path`).

phai-sql (the database engine) sits beside this repository, at `../phai-sql`.

| | |
|---|---|
| `apps/studio` | Phai Studio |
| `crates/phai-ui` | Win32 controls, CSS themes, layout, the Grid, Thai/English, window photos |
| `crates/phai-form` | the `.phf` form file and the code it becomes ([docs/phaiform.md](docs/phaiform.md)) |
| `crates/phai-editor` | the code editor |
| `crates/phai-data` | databases: MySQL / MariaDB, PostgreSQL, SQLite files and more |
| `crates/phai-chart` | charts, drawn the same on Windows and the web |
| `crates/phai-web` | the same forms in a browser (WebAssembly) |
| `crates/phai-pack`, `apps/setup` | the setup program Publish makes |
| `crates/phai-debug`, `crates/phai-design` | the debugger; spacing and ready-made windows |
| `apps/sample`, `apps/gallery` | a program from generated code; every control in every theme |
| `docs/help` | the Thai guide (built from `docs/help-src`) |

Every window can be checked by its picture: `PHAI_SHOT=out.png` photographs any phai-ui program.
To help, see [CONTRIBUTING.md](CONTRIBUTING.md).

---

## สัญญาอนุญาต / License

ใบอนุญาตไผ่ 1.1 / Phai License 1.1 - see [LICENSE](LICENSE). © 2026 Phai Family by Monrak Net (Kirati Kittikhun).

- ใช้ฟรี ซอร์สโค้ดเปิดให้อ่านและเรียนได้ฟรี / free to use; the source is open to read and to learn from.
- แก้ตัว Phai Studio แล้ว compile หรือแจกฉบับที่แก้ ต้องมีหนังสืออนุญาตที่ Kirati Kittikhun ลงนาม ฉบับที่ไผ่ปล่อยเอง
  แจกต่อได้ฟรีโดยไม่แก้ / changing Phai Studio and compiling or giving out the changed version needs a licence signed by
  Kirati Kittikhun; Phai's own releases may be passed on free, unchanged.
- โปรแกรมที่ทำด้วย Phai Studio เป็นของผู้สร้าง ขายได้ รวมไลบรารีที่ติดไปกับโปรแกรม / what you make with Phai Studio is yours to sell,
  the libraries it carries included.
- ขายตัว Phai Studio เอง โดยเฉพาะเมื่อเปลี่ยนชื่อ ต้องมีหนังสืออนุญาตที่ Kirati Kittikhun ลงนาม / selling Phai Studio itself,
  above all renamed, needs a licence signed by Kirati Kittikhun.

คำถาม (ขายโปรแกรม, fork, อะไรนับว่าแข่ง) / Questions: [docs/license-faq.md](docs/license-faq.md).
รุ่นที่ออกไปแล้วคงใบอนุญาตเดิม: ถึง 0.2.7 MIT, 0.2.8 ถึง 0.2.26 PolyForm Perimeter 1.0.1 (ไลบรารี MIT) ดู [NOTICE](NOTICE) /
Releases made before keep theirs: up to 0.2.7 MIT, 0.2.8 to 0.2.26 PolyForm Perimeter 1.0.1 (libraries MIT); see [NOTICE](NOTICE).
"Phai Studio" และโลโก้ไผ่เป็นของ Monrak Net / "Phai Studio" and the bamboo logo are Monrak Net's.
