<?php
// phai-studio.monrak.net - Phai Studio's own page, in the look of phai-erp.monrak.net.
// Thai or English (?lang=, then a cookie, then the browser's language). The installer is
// downloaded from GitHub Releases through /download/setup, which counts it; /seen counts visitors (kept in storage/counts.json, not shown on the page).

declare(strict_types=1);

$release = json_decode((string) @file_get_contents(__DIR__ . '/release.json'), true) ?: [
    'version' => '0.1.0', 'file' => 'PhaiStudio-0.1.0-setup.exe', 'size' => 3955989,
    'sha256' => '', 'date' => '2026-11-18',
];
$github = 'https://github.com/kirati-ai/phai-studio';
$setupUrl = $github . '/releases/download/v' . $release['version'] . '/' . $release['file'];

$storage = __DIR__ . '/storage';
$countsFile = $storage . '/counts.json';

/** The counts, changed by $change under a lock when given. */
function counts(string $file, ?callable $change = null): array
{
    $dir = dirname($file);
    if (!is_dir($dir)) {
        @mkdir($dir, 0775, true);
    }
    $h = @fopen($file, 'c+');
    if (!$h) {
        return ['downloads' => 0, 'visitors' => 0];
    }
    flock($h, $change ? LOCK_EX : LOCK_SH);
    $c = json_decode((string) stream_get_contents($h), true) ?: [];
    $c += ['downloads' => 0, 'visitors' => 0];
    if ($change) {
        $c = $change($c);
        ftruncate($h, 0);
        rewind($h);
        fwrite($h, json_encode($c));
        fflush($h);
    }
    flock($h, LOCK_UN);
    fclose($h);
    return $c;
}

// Where the site sits: / on phai-studio.monrak.net, /phai-studio/ under a local web server.
$B = rtrim(str_replace(chr(92), '/', dirname($_SERVER['SCRIPT_NAME'] ?? '/index.php')), '/') . '/';
$path = '/' . ltrim(substr(parse_url($_SERVER['REQUEST_URI'] ?? '/', PHP_URL_PATH) ?: '/', strlen($B)), '/');
$path = rtrim($path, '/');

/** A crawler, a script or an AI collecting pages - counted as nobody. */
function is_bot(): bool
{
    $ua = strtolower($_SERVER['HTTP_USER_AGENT'] ?? '');
    return $ua === '' || (bool) preg_match('/bot|crawl|spider|slurp|curl|wget|python|httpclient|java\/|go-http|headless|preview|scan|monitor|fetch|gptbot|claude|perplexity|bytespider|facebookexternal|whatsapp|telegram|discord|slack/', $ua);
}

if ($path === '/download/setup') {
    // Every download counts, bots too (the owner's wish); a HEAD only checks the link, so it doesn't.
    if (($_SERVER['REQUEST_METHOD'] ?? 'GET') === 'GET') {
        counts($countsFile, fn ($c) => ['downloads' => $c['downloads'] + 1] + $c);
    }
    header('Location: ' . $setupUrl, true, 302);
    exit;
}
if ($path === '/seen') {
    if (empty($_COOKIE['seen']) && !is_bot()) {
        counts($countsFile, fn ($c) => ['visitors' => $c['visitors'] + 1] + $c);
        setcookie('seen', '1', ['expires' => time() + 86400 * 365, 'path' => $B, 'samesite' => 'Lax', 'secure' => !empty($_SERVER['HTTPS'])]);
    }
    http_response_code(204);
    exit;
}

$lang = $_GET['lang'] ?? $_COOKIE['lang'] ?? null;
if (isset($_GET['lang']) && in_array($_GET['lang'], ['th', 'en'], true)) {
    setcookie('lang', $_GET['lang'], ['expires' => time() + 86400 * 365, 'path' => $B, 'samesite' => 'Lax']);
}
if (!in_array($lang, ['th', 'en'], true)) {
    $lang = str_starts_with(strtolower($_SERVER['HTTP_ACCEPT_LANGUAGE'] ?? 'th'), 'en') ? 'en' : 'th';
}
$th = $lang === 'th';

// The Rust Lovers Community, a question-and-answer board (/board): its own pages, from board.php.
define('PHAI_SITE', true);
require __DIR__ . '/board.php';
board_page($path, $B, $th, $storage);
$c = counts($countsFile);
// The download count, shown always (the owner wants it seen, small or not).
$showCount = true;

function e(string $s): string
{
    return htmlspecialchars($s, ENT_QUOTES, 'UTF-8');
}
function v(string $f): string
{
    global $B;
    return $B . 'assets/' . $f . '?v=' . (@filemtime(__DIR__ . '/assets/' . $f) ?: 1);
}
$mb = number_format($release['size'] / 1048576, 1);
// A phone or tablet: Phai Studio installs on Windows only, so it gets a way to send the page to a
// computer instead of a download it cannot use.
$phone = (bool) preg_match('/Android|iPhone|iPad|iPod|Mobile/i', $_SERVER['HTTP_USER_AGENT'] ?? '');
$date = date($th ? 'd/m/Y' : 'd M Y', strtotime($release['date']));

$T = $th ? [
    'title' => 'Phai Studio — เขียนโปรแกรม Windows ด้วย Rust ออกแบบหน้าจอแบบลากวาง ใช้ฟรี พร้อมคู่มือภาษาไทย',
    'desc' => 'Phai Studio เครื่องมือเขียนโปรแกรม (IDE) ใช้ฟรี ดูซอร์สโค้ดได้ สำหรับสร้างโปรแกรม Windows ด้วยภาษา Rust ลากวางออกแบบหน้าจอ เขียนโค้ด ดีบัก ทดสอบ และทำตัวติดตั้งได้ในที่เดียว หน้าจอภาษาไทย พร้อมคู่มือสอน Rust ภาษาไทยสำหรับมือใหม่',
    'nav' => ['features' => 'ความสามารถ', 'learn' => 'คู่มือภาษาไทย', 'install' => 'วิธีติดตั้ง', 'download' => 'ดาวน์โหลด'],
    'tag' => 'วิทยาทาน · ดูซอร์สโค้ดได้ · ฟรี',
    'h1' => 'เขียนโปรแกรม Windows ด้วย Rust <em>ออกแบบหน้าจอแบบลากวาง</em>',
    'lead' => 'ลากวางปุ่ม ช่องกรอก ตาราง ลงบนฟอร์ม ดับเบิลคลิกเขียนโค้ด Rust กด F5 ก็ได้โปรแกรม Windows จริง (ลง Rust ครั้งแรกครั้งเดียว ฟรี) พร้อมตัวแก้โค้ดที่เติมคำให้ ดีบักเกอร์ เทสต์ Git และทำตัวติดตั้งให้ด้วย หน้าจอภาษาไทย และมีคู่มือสอน Rust ภาษาไทยในตัว',
    'btnDownload' => 'ดาวน์โหลดตัวติดตั้ง', 'btnGithub' => 'โค้ดบน GitHub', 'btnGuide' => 'อ่านคู่มือภาษาไทย',
    'meta' => fn ($c) => "รุ่น {$release['version']} · {$mb} MB · Windows 10/11 (64 บิต) · <b>ดาวน์โหลดแล้ว {$c['downloads']} ครั้ง</b>",
    'learnH' => 'เรียนเขียนโปรแกรมด้วยภาษาไทย',
    'learnSub' => 'คู่มือภาษาไทยในตัวโปรแกรม สำหรับนักเรียน นักศึกษา และคนทำงานที่อยากเขียนโปรแกรมเอง มีสองส่วน: เครื่องมือทุกตัวใน Toolbox ทีละหน้า และบทเรียนภาษา Rust ตั้งแต่ศูนย์ ทุกตัวอย่างลองรันได้จริง',
    'toolsH' => 'เครื่องมือทีละตัว', 'toolsSub' => '43 หน้า ทุกเครื่องมือใน Toolbox และฟอร์ม: ใช้ทำอะไร ตัวอย่างโค้ด Method, Properties และ Events - เลือก control บนฟอร์มแล้วกด F1 เปิดหน้าของมันทันที',
    'rustH' => 'ภาษา Rust ทีละบท', 'rustSub' => '11 บท ตั้งแต่ตัวแปรจนถึง thread พร้อมบทอ่านข้อความ error ของคอมไพเลอร์',
    'madeH' => 'สร้างด้วย Phai Studio', 'madeSub' => 'โปรแกรมจริงที่ทุกหน้าต่างออกแบบใน Phai Studio และ build, debug, ทำตัวติดตั้งด้วย Phai Studio',
    'madeName' => 'คอนโซลของ Phai Desk', 'madeP' => 'โปรแกรมรีโมทและดูแลคอมพิวเตอร์ในสำนักงาน ทั้ง 7 หน้าต่าง (รายการเครื่อง ดูจอ ส่งไฟล์ แชท โปรแกรมในเครื่อง log) ออกแบบด้วยการลากวางใน Phai Studio แล้วทำตัวติดตั้งด้วย Publish',
    'madeLink' => 'รู้จัก Phai Desk',
    'deskShots' => [
        ['desk-main', 'คอมทุกเครื่องในสำนักงาน', 'หน้าต่างหลักของ Phai Desk ตอนโปรแกรมทำงาน (รายชื่อเครื่องในภาพเป็นข้อมูลตัวอย่าง)'],
        ['desk-design-software', 'ออกแบบหน้าต่าง "โปรแกรมในเครื่อง"', 'หน้าต่างเดียวกันนี้ในตัวออกแบบของ Phai Studio'],
        ['phaidesk', 'โปรแกรมในเครื่อง ตอนทำงานจริง', 'ฟอร์มที่ออกแบบไว้ กลายเป็นโปรแกรมที่อ่านรายการจริงของเครื่อง'],
        ['desk-design-files', 'ออกแบบหน้าต่าง "ไฟล์"', 'แถบเครื่องมือ ช่องที่อยู่ และรายการไฟล์'],
        ['desk-files', 'ไฟล์ ตอนทำงานจริง', 'เปิดดูไฟล์ของเครื่องที่ดูแลอยู่'],
        ['desk-code', 'โค้ดของหน้าต่าง "ไฟล์"', 'โค้ด Rust ของหน้าต่างนี้ เปิดในตัวแก้โค้ดของ Phai Studio'],
        ['desk-project', 'หน้าต่างหลัก ในตัวออกแบบ', 'ทุกหน้าต่างของ Phai Desk เป็นไฟล์ฟอร์มในโปรเจกต์เดียว'],
    ],
    'deskMore' => [
        'desk-main' => ['ไอคอนเขียว = ออนไลน์ เทา = ปิดอยู่ แดง = ขอความช่วยเหลือ', 'ใต้ไอคอนบอกชื่อเครื่องและคนที่ใช้อยู่', 'คลิกขวาเพื่อรีโมทดูจอ แชท หรือเปิดไฟล์'],
        'desk-design-software' => ['ลากช่องค้นหา ป้าย และตารางลงบนฟอร์ม', 'ตารางแสดงข้อมูลตัวอย่างระหว่างออกแบบ', 'ไฟล์ทั้งหมดของ Phai Desk อยู่ในหน้าต่าง Project ทางขวา'],
        'phaidesk' => ['ทุกโปรแกรมที่ลงไว้ พร้อมรุ่นและผู้ผลิต', 'พิมพ์ในช่องค้นหาแล้วกรองทันที', 'โค้ดที่อ่านรายการเขียนด้วย Rust ในไฟล์ของฟอร์มนั้น'],
        'desk-design-files' => ['ปุ่มขึ้นโฟลเดอร์ ดาวน์โหลด อัปโหลด และลบ อยู่บนแถบเครื่องมือ', 'กล่องเลือกไฟล์สำหรับอัปโหลดวางไว้ใต้ฟอร์ม', 'ตั้งค่าทุกอย่างในหน้าต่าง Properties'],
        'desk-files' => ['ดับเบิลคลิกเพื่อเข้าโฟลเดอร์', 'ดาวน์โหลด อัปโหลด และลบไฟล์', 'แถบล่างบอกจำนวนรายการ'],
        'desk-code' => ['หน้าตาอยู่ใน files_form_ui.rs ที่ Phai Studio เขียนให้เอง', 'ส่วนที่ทำงานเขียนเองใน files_form.rs', 'บอกจำนวนที่ถูกใช้ เติมคำ และไปยังที่ประกาศ ด้วย rust-analyzer'],
        'desk-project' => ['เมนู แถบเครื่องมือ และรายการเครื่อง วางด้วยการลากจาก Toolbox', 'Build และ Debug ได้จากเมนูเดียวกัน', 'Publish ทำตัวติดตั้งของ Phai Desk ให้'],
    ],
    'demosH' => 'โปรแกรมตัวอย่างในคู่มือ', 'demosSub' => '42 โปรแกรมเล็ก ๆ หนึ่งโปรแกรมต่อหนึ่งเครื่องมือ ทุกตัว build ได้จริง พร้อมโค้ดให้ลองแก้ - กดดูวิธีเขียน',
    'demos' => [
        ['grid', 'ตารางข้อมูล', 'หาค่าเฉลี่ย เรียงคะแนน'],
        ['tree', 'ต้นไม้', 'เลือกสัตว์ตามหมวด'],
        ['tabs', 'แท็บ', 'สลับหน้าด้วยปุ่ม'],
        ['calendar', 'ปฏิทินเดือน', 'เลือกวันจากปฏิทิน'],
        ['richtext', 'กล่องข้อความยาว', 'ค้นหาคำ แล้วบันทึก'],
        ['split', 'แบ่งหน้าต่าง', 'ลากเส้นแบ่งได้'],
        ['list', 'รายการหลายคอลัมน์', 'คลิกเลือกนักเรียน'],
        ['progress', 'แถบความคืบหน้า', 'นับถอยหลังด้วย Timer'],
    ],
    'learn' => [
        ['ti-player-play', 'บทที่ 1–3', 'เริ่มต้น ตัวแปรและชนิดข้อมูล if / loop / match', 'rust-01'],
        ['ti-key', 'บทที่ 4', 'ความเป็นเจ้าของ (ownership) และการยืม หัวใจของ Rust อธิบายด้วยภาพ', 'rust-04'],
        ['ti-box', 'บทที่ 5–7', 'struct, enum, การจัดการข้อผิดพลาด, Vec และ HashMap', 'rust-05'],
        ['ti-puzzle', 'บทที่ 8–9', 'trait, generic, โมดูล และการเขียนเทสต์', 'rust-08'],
        ['ti-alert-triangle', 'บทที่ 10', 'อ่านข้อความ error ของคอมไพเลอร์ให้เป็น พร้อมวิธีแก้ที่เจอบ่อย', 'rust-10'],
        ['ti-arrows-split', 'บทที่ 11', 'ทำงานหลายอย่างพร้อมกันด้วย thread อย่างปลอดภัย', 'rust-11'],
    ],
    'tools' => [
        ['form', 'ฟอร์ม', 'เปิดหน้าต่าง กล่องถาม ถามก่อนปิด'],
        ['button', 'ปุ่ม', 'กดแล้วทำอะไรสักอย่าง'],
        ['edit', 'ช่องข้อความ', 'อ่านและตรวจสิ่งที่พิมพ์'],
        ['combo', 'รายการเลือก', 'เลือกหนึ่งอย่างจากรายการ'],
        ['list', 'รายการ', 'ตารางหลายคอลัมน์'],
        ['grid', 'ตารางข้อมูล', 'แก้ในช่อง เรียง ส่งออก'],
        ['timer', 'ตัวจับเวลา', 'ทำซ้ำทุกวินาที'],
        ['printdocument', 'เอกสารสำหรับพิมพ์', 'วาดหน้ากระดาษแล้วพิมพ์'],
    ],
    'learnBtn' => 'เปิดคู่มือ', 'learnShot' => 'โปรแกรมหน้าจอภาษาไทยที่สร้างด้วย Phai Studio',
    'featH' => 'ครบตั้งแต่ออกแบบหน้าจอ จนถึงตัวติดตั้ง',
    'featSub' => 'ทุกอย่างที่ต้องใช้ทำโปรแกรม Windows หนึ่งตัว อยู่ในโปรแกรมเดียว',
    'feat' => [
        ['ti-layout-dashboard', 'ออกแบบฟอร์ม', 'ลากวางปุ่ม ช่องกรอก ตาราง เมนู แถบเครื่องมือ จัดแนว จัดระยะ แก้คุณสมบัติในหน้าต่าง Properties'],
        ['ti-code', 'ตัวแก้โค้ด', 'สีตามไวยากรณ์ เติมคำอัตโนมัติ ไปยังที่ประกาศ หาที่ใช้ เปลี่ยนชื่อ จัดรูปแบบ พับโค้ด ด้วย rust-analyzer'],
        ['ti-table', 'ตารางข้อมูล', 'แก้ในช่องได้ กรองที่หัวคอลัมน์ จัดกลุ่ม ผลรวม ค้นหา ตารางหลัก-ย่อย และส่งออกเป็น Excel, PDF, CSV'],
        ['ti-database', 'ฐานข้อมูล', 'ต่อ PostgreSQL, MySQL/MariaDB, SQLite ออกแบบตาราง รันคำสั่ง SQL และผูกข้อมูลกับฟอร์มโดยไม่ต้องเขียนโค้ด'],
        ['ti-printer', 'รายงานพิมพ์', 'ออกแบบรายงานด้วยการลากวาง หัว-ท้ายกระดาษ จัดกลุ่ม ผลรวม ดูก่อนพิมพ์ และบันทึกเป็น PDF'],
        ['ti-palette', 'ตกแต่งด้วย CSS', 'สี เส้นขอบ มุมมน เงา สีไล่ และภาพเคลื่อนไหว ของทั้งโปรแกรมจากไฟล์ธีมเดียว พร้อมตัวแก้ธีม'],
        ['ti-device-mobile', 'เว็บและมือถือ', 'ฟอร์มเดิมรันในเบราว์เซอร์ และติดตั้งลงมือถือได้ทั้ง Android และ iPhone เผยแพร่เว็บแอปได้จาก Phai Studio'],
        ['ti-hammer', 'Build และ Publish', 'build แบบ Debug/Release เพิ่มไลบรารีจาก crates.io แล้ว Publish เป็นตัวติดตั้งไฟล์เดียว พร้อมไอคอนของโปรแกรม'],
        ['ti-bug', 'ดีบักเกอร์ของตัวเอง', 'breakpoint ทีละบรรทัด ดูตัวแปร call stack thread หน่วยความจำ disassembly และ data breakpoint'],
        ['ti-flask', 'เทสต์และ Code Coverage', 'รันเทสต์ทั้งหมดหรือทีละตัว เห็นผลผ่าน/ไม่ผ่าน และแถบสีบอกบรรทัดที่เทสต์ครอบคลุม'],
        ['ti-git-branch', 'Git', 'commit, push, pull, branch, ประวัติไฟล์, blame และหน้าต่างแก้ conflict'],
        ['ti-language', 'ไทย / อังกฤษ', 'สลับภาษาหน้าจอได้ทันที โปรแกรมที่สร้างก็ทำสองภาษาได้ และแสดงตัวอักษรไทยถูกต้อง'],
    ],
    'shotsH' => 'หน้าจอจริง', 'shotsSub' => 'ภาพจากการใช้งานจริง หน้าตาแบบ Windows มาตรฐาน ใช้งานคุ้นมือทันที',
    'shots' => [
        ['designer', 'ออกแบบฟอร์ม', 'ลากวางปุ่ม ช่องกรอก และตาราง แล้วแก้คุณสมบัติในหน้าต่าง Properties'],
        ['templates', 'เริ่มจากแม่แบบ', 'New Project มีแม่แบบ 13 แบบ ตั้งแต่โปรแกรมหน้าต่างเดียว ฐานข้อมูล รายงาน ไปจนถึงแดชบอร์ดผู้ดูแลระบบ'],
        ['theme', 'แต่งธีม', 'เลือกธีมสำเร็จรูป หรือปรับสีทุกส่วนของหน้าจอ เห็นผลทันทีก่อนบันทึก'],
        ['help', 'คู่มือทุกเครื่องมือ', 'ทุก control ใน Toolbox มีหน้าคู่มือภาษาไทย พร้อมตัวอย่างโค้ด - กด F1 เปิดได้ทันที'],
        ['editor', 'ตัวแก้โค้ด', 'สีตามไวยากรณ์ จำนวนที่ใช้งาน และเติมคำอัตโนมัติด้วย rust-analyzer'],
        ['debugger', 'ดีบักทีละบรรทัด', 'หยุดที่ breakpoint และดู thread ทั้งหมดของโปรแกรม'],
        ['breakpoints', 'Breakpoints', 'breakpoint แบบมีเงื่อนไข และนับจำนวนครั้ง เปิดปิดได้จากรายการ'],
        ['memory', 'หน่วยความจำ', 'ดูค่าในหน่วยความจำแบบ hex ระหว่างหยุดโปรแกรม'],
        ['disassembly', 'Disassembly', 'ดูภาษาเครื่อง คู่กับบรรทัดในซอร์สโค้ด'],
        ['tests', 'เทสต์', 'รันเทสต์ทั้งหมดหรือทีละตัว เห็นผลผ่านและไม่ผ่าน'],
        ['coverage', 'Code Coverage', 'แถบสีบอกบรรทัดที่เทสต์ครอบคลุม และยังไม่ครอบคลุม'],
        ['program', 'โปรแกรมที่สร้าง', 'โปรแกรม Windows หน้าจอภาษาไทย ที่สร้างด้วย Phai Studio'],
    ],
    'shotMore' => [
        'designer' => ['ลากเครื่องมือจาก Toolbox ทางซ้ายมาวางบนฟอร์ม', 'เลือก control แล้วแก้ค่าในหน้าต่าง Properties ทางขวา', 'ดับเบิลคลิก control เพื่อเขียนโค้ดตอนผู้ใช้กด', 'กด F1 เปิดคู่มือของ control ที่เลือกอยู่'],
        'templates' => ['ค้นหาแม่แบบ แยกเป็นกลุ่ม: พื้นฐาน ทั่วไป งานธุรกิจ แบบที่คุ้นเคย และโรงเรียน', 'เห็นภาพโปรแกรมที่จะได้ก่อนสร้าง', 'ได้ฟอร์ม โค้ด และข้อความภาษาไทยครบ กด F5 รันได้ทันที', 'อ่านโค้ดของแม่แบบเป็นตัวอย่างเรียนรู้ได้'],
        'theme' => ['คลิกธีมสำเร็จรูปด้านบนเพื่อเริ่ม', 'ปรับสีทีละส่วน เช่น สีหลัก พื้นหลัง ตัวอักษร', 'ดูผลในตัวอย่างทางขวาทันที ก่อนกดบันทึก', 'ธีมเป็นไฟล์ CSS ไฟล์เดียว ใช้กับทั้งโปรแกรม'],
        'help' => ['ทุก control ใน Toolbox มีหน้าของตัวเอง 43 หน้า', 'บอกว่าใช้ทำอะไร พร้อมภาพโปรแกรมตัวอย่าง', 'โค้ดตัวอย่างทุกชิ้น build ได้จริง', 'มี Method, Properties และ Events ครบ ค้นหาในเมนูได้'],
        'editor' => ['สีตามไวยากรณ์ของ Rust อ่านง่าย', 'บอกจำนวนที่ถูกเรียกใช้เหนือฟังก์ชันและ struct', 'เติมคำ ไปยังที่ประกาศ เปลี่ยนชื่อ ด้วย rust-analyzer', 'พับโค้ดเป็นส่วน ๆ ได้'],
        'debugger' => ['คลิกหน้าบรรทัดเพื่อตั้ง breakpoint (จุดแดง)', 'กด F5 โปรแกรมหยุดที่บรรทัดนั้น ลูกศรเหลืองชี้บรรทัดที่จะทำต่อ', 'เดินทีละบรรทัด แล้วดูค่าตัวแปรที่แท็บด้านล่าง', 'Locals, Watch, Call Stack และ Threads อยู่ในที่เดียว'],
        'breakpoints' => ['รวม breakpoint ทุกจุดในโปรเจกต์', 'ใส่เงื่อนไขให้หยุดเฉพาะเมื่อจริง เช่น i == 5', 'ให้หยุดเมื่อผ่านครบจำนวนครั้งที่ตั้งไว้', 'ติ๊กเปิด-ปิดได้โดยไม่ต้องลบ'],
        'memory' => ['ระหว่างโปรแกรมหยุด ดูหน่วยความจำเป็นเลขฐานสิบหก', 'เห็นทั้งตัวเลขและตัวอักษรที่เก็บอยู่', 'เหมาะกับการเรียนว่าข้อมูลถูกเก็บอย่างไร'],
        'disassembly' => ['ภาษาเครื่องที่ Rust แปลออกมาจริง', 'แต่ละช่วงคู่กับบรรทัดซอร์สโค้ดที่มา', 'เห็นว่าโค้ดที่เขียนกลายเป็นคำสั่งอะไรบ้าง'],
        'tests' => ['รวมเทสต์ #[test] ทุกตัวในโปรเจกต์', 'รันทั้งหมดหรือเลือกรันทีละตัว', 'เห็นทันทีว่าตัวไหนผ่าน ตัวไหนไม่ผ่าน และเพราะอะไร'],
        'coverage' => ['รันเทสต์แล้ววัดว่าเทสต์วิ่งผ่านบรรทัดไหนบ้าง', 'แถบสีข้างบรรทัดบอกบรรทัดที่ครอบคลุมแล้ว และที่ยังไม่ครอบคลุม', 'รู้ว่าควรเขียนเทสต์เพิ่มตรงไหน'],
        'program' => ['โปรแกรม Windows จริงที่สร้างจาก Phai Studio', 'ได้ไฟล์ .exe ไฟล์เดียว ใช้แค่ Visual C++ runtime ที่เครื่องส่วนใหญ่มีอยู่แล้ว', 'หน้าจอภาษาไทยได้เต็มที่', 'Publish ทำตัวติดตั้งให้'],
    ],
    'phoneH' => 'Phai Studio ติดตั้งบนคอม Windows', 'phoneP' => 'ส่งลิงก์นี้ไปเปิดบนคอมเพื่อดาวน์โหลด ระหว่างนี้อ่านคู่มือภาษาไทยบนมือถือได้เลย',
    'phoneShare' => 'ส่งลิงก์ไปเปิดบนคอม', 'phoneCopied' => 'คัดลอกลิงก์แล้ว วางในแชทหรืออีเมลถึงตัวเองได้เลย', 'phoneShareText' => 'Phai Studio เขียนโปรแกรม Windows ด้วย Rust พร้อมคู่มือภาษาไทย - เปิดบนคอมเพื่อดาวน์โหลด',
    'statWin' => 'ใช้กับ',
    'statDownloads' => 'ดาวน์โหลดแล้ว', 'statVersion' => 'เวอร์ชัน', 'cta' => 'ดาวน์โหลด',
    'zoom' => 'คลิกเพื่อดูภาพเต็ม', 'prev' => 'ก่อนหน้า', 'next' => 'ถัดไป', 'close' => 'ปิด',
    'whyH' => 'ทำไมต้อง Phai Studio',
    'why' => [
        ['ฟรีทุกฟีเจอร์ ไม่มีรุ่นเสียเงิน', 'ใช้ทำโปรแกรมขายได้ ไลบรารีที่ติดไปกับโปรแกรมเป็นสัญญาอนุญาต MIT'],
        ['โปรแกรมที่ได้เล็กและเร็ว', 'เป็นโปรแกรม Windows แท้ ไฟล์ .exe เดียว ไม่ต้องลง .NET หรือเฟรมเวิร์กใหญ่ ใช้แค่ Visual C++ runtime ของ Microsoft ที่เครื่องส่วนใหญ่มีอยู่แล้ว'],
        ['ภาษา Rust ปลอดภัยตั้งแต่ตอนเขียน', 'คอมไพเลอร์จับข้อผิดพลาดเรื่องหน่วยความจำและ thread ให้ก่อนโปรแกรมจะได้รัน'],
        ['หน้าจอที่คุ้นมือ', 'เมนู แถบเครื่องมือ Toolbox, Properties และ Solution อยู่ในที่ที่คาดไว้ เริ่มใช้ได้ทันที'],
        ['เหมาะกับมือใหม่', 'หน้าจอภาษาไทย คู่มือภาษาไทย มีบทสอนอ่านข้อความ error และโปรเจกต์ตัวอย่างให้ลอง'],
        ['ไม่เก็บข้อมูลผู้ใช้', 'ไม่มี telemetry ไม่ต้องสมัครสมาชิก ส่งข้อมูลออกเฉพาะเมื่อสั่งเอง เช่น ดาวน์โหลด crate หรือ push Git'],
    ],
    'insH' => 'ติดตั้งใน 3 ขั้น', 'insSub' => 'ใช้กับ Windows 10 หรือ 11 แบบ 64 บิต · ครั้งแรกต้องลง Rust ด้วย (ฟรี ลงครั้งเดียว ใช้พื้นที่รวมราว 7 GB เวลาราว 15–30 นาทีตามความเร็วเน็ต)',
    'ins' => [
        '<b>ดาวน์โหลดตัวติดตั้ง</b> แล้วดับเบิลคลิก เลือกที่ติดตั้งและทางลัดบนเดสก์ท็อป',
        '<b>ติดตั้ง Rust</b> (ฟรี) ถ้ายังไม่มี ตอน build ครั้งแรก Phai Studio จะพาไปที่ <a href="https://rustup.rs" rel="noopener">rustup.rs</a> ให้ดาวน์โหลด <code>rustup-init.exe</code> แล้วติดตั้งตามค่าเริ่มต้น ตัวติดตั้งจะพาลง Microsoft C++ Build Tools (ฟรี) ให้ด้วย',
        '<b>เปิด Phai Studio</b> เลือก "สร้างโปรเจกต์ใหม่" แล้วกด F5 กด F1 เมื่อไรก็ได้เพื่อเปิดคู่มือ',
    ],
    'smart' => 'ครั้งแรกที่เปิดตัวติดตั้ง Windows อาจขึ้นหน้าจอสีฟ้า "Windows protected your PC" เพราะ Phai Studio ยังเป็นโปรแกรมใหม่ที่ยังไม่มีใบรับรองเซ็นโค้ด กด <b>More info</b> แล้วกด <b>Run anyway</b> ได้เลย ตัวติดตั้งสร้างจากซอร์สโค้ดบน GitHub โดยอัตโนมัติ ตรวจดูได้ทุกขั้น',
    'uninst' => 'ถอนการติดตั้งได้ที่ Settings > Apps เหมือนโปรแกรมทั่วไป',
    'supH' => 'เรียนไปด้วยกัน', 'supSub' => 'ฟรี ไม่มีค่าสมาชิก ไม่ต้องลงทะเบียน',
    'selfH' => 'เริ่มเรียนเอง', 'selfP' => 'ดาวน์โหลด เปิดคู่มือภาษาไทย แล้วทำตามทีละบท ค่อย ๆ ไปตามจังหวะของตัวเอง',
    'proH' => 'ช่วยกันทำให้ดีขึ้น', 'proP' => 'Phai Studio เพิ่งเริ่มต้น ผู้สร้างเองก็กำลังหัดเขียน Rust ไปพร้อมกับทุกคน เจอปัญหา อยากได้อะไรเพิ่ม หรืออยากช่วย บอกกันได้เลย',
    'pro' => [
        'แจ้งปัญหาหรือขอความสามารถใหม่ที่ <a href="https://github.com/kirati-ai/phai-studio/issues" rel="noopener">GitHub Issues</a>',
        'แก้โค้ดหรือคู่มือแล้วส่ง pull request มาได้',
        'ชอบก็กดดาวบน GitHub และบอกต่อเพื่อนที่อยากหัดเขียนโปรแกรม',
        'อยากคุยเรื่องอื่น ๆ หรืออยากให้ช่วย ทักมาที่ <a href="https://www.monrak.net/">Monrak Net</a> ได้เลย',
    ],
    'contact' => 'คุยกับ Monrak Net',
    'histH' => 'มีอะไรใหม่',
    'histSub' => 'ความสามารถหลักที่เพิ่มในแต่ละรุ่น (รายละเอียดทุกการแก้ไขอยู่ใน <a href="' . $github . '/commits/main" rel="noopener">ประวัติบน GitHub</a>)',
    'hist' => [
        ['0.2.24', '6 ธ.ค. 2569', [
            'หน้าเว็บในโปรแกรมวาดด้วยเครื่องยนต์เว็บของไผ่เอง (Phai Web Runtime) ติดตั้งครั้งเดียวใช้ได้ทุกโปรแกรม ไม่ต้องพึ่งเบราว์เซอร์ที่เครื่องมี control browser เดิมใช้ได้เลยไม่ต้องแก้โค้ด และ Publish ใส่ตัวติดตั้งของมันไปให้เองเมื่อโปรแกรมมีหน้าเว็บ (ทดสอบบน Windows แล้ว ตัวติดตั้งของ Phai Web Runtime จะแจกตามมา)',
            'Build > รันเป็นแอป: โปรแกรมแบบเว็บเปิดในหน้าต่างของตัวเอง มีชื่อและไอคอนของโปรแกรม',
            'เลขแบบไทยในรายการและรายงาน: ๑ ๒ ๓, ก ข ค, เลขโรมัน และอื่น ๆ ตามมาตรฐาน CSS Counter Styles เช่นท้ายรายงาน "หน้า {page:thai} จาก {pages:thai}"',
            'ฟอร์มของ Phai OS ทำได้มากขึ้น: dock ที่ไอคอนพองเมื่อชี้และหน้าต่างไหลเข้าไอคอน, combo, รายการแบบแถวบางมีคอลัมน์และเมนู "…" ของแต่ละแถว, ปุ่มตัวเลือกที่สว่างเมื่อเลือก, ช่องรหัสผ่านมีลูกตาเปิดดู, ชุด cursor ของโปรเจกต์ และเลิกใช้ตัวหนา',
            'แก้ตัวติดตั้ง: โปรเจกต์ที่มีกราฟ build ไม่ผ่านเพราะตัวติดตั้งขาดไลบรารีของกราฟ',
        ]],
        ['0.2.23', '5 ธ.ค. 2569', [
            'Phai Studio เป็นสีน้ำเงิน ทั้งหน้าต่าง โลโก้ ไอคอนโปรแกรมและไอคอนไฟล์ จะได้ต่างจากโปรแกรมที่สร้าง ซึ่งยังเป็นสีเขียวของไผ่ ฟอร์มที่ออกแบบ หน้าดูตัวอย่าง และตัวแก้ธีม แสดงตามธีมของโปรเจกต์เหมือนตอนโปรแกรมรันจริง',
            'phai-ui: หน้าต่างแต่ละบานมีธีมของตัวเองได้ (theme::set_for_window) เช่น ช่องดูตัวอย่างในโปรแกรมที่ใช้ธีมต่างจากตัวโปรแกรม',
        ]],
        ['0.2.22', '5 ธ.ค. 2569', [
            'ออกแบบหน้าจอของ Phai OS ใน Studio: ฟอร์มที่ตั้ง platform = "phai" วาดเป็นแก้วหยดน้ำในหน้าออกแบบเหมือนบนเครื่องจริง มีปุ่ม ช่องพิมพ์ภาษาไทย แท็บแบบเบราว์เซอร์ เมนู รายการ หน้าเอกสาร ช่องรหัสผ่าน ธีมสว่าง/มืด และสองภาษา พร้อมนำเข้าไอคอน SVG ของโปรเจกต์ (Project > นำเข้าไอคอน)',
            'โปรแกรมที่ทำด้วย Studio มีเมนู Help > ตรวจหารุ่นใหม่ ของตัวเอง ตัวติดตั้งให้คนเลือกชนิดไฟล์ที่โปรแกรมเปิด และปุ่มลัดในเมนู (เช่น F5) ใช้ได้ทุกโปรแกรม',
            'ไฟล์ฐานข้อมูลเปิดด้วย phai-sql ฐานข้อมูลของไผ่เองเป็นหลัก (รวมไฟล์ที่เข้ารหัส)',
        ]],
        ['0.2.21', '2 ธ.ค. 2569', [
            'ปุ่มลัดเหมือน Visual Studio: F4 หน้าต่าง Properties, F7/Shift+F7 สลับโค้ดกับหน้าออกแบบ, Ctrl+F4 ปิดแท็บ, Ctrl+- ย้อนกลับ, Ctrl+Break ยกเลิกการ build, Ctrl+Shift+F5 เริ่ม debug ใหม่ และในตัวแก้โค้ด Ctrl+L ตัดบรรทัด, Ctrl+Enter แทรกบรรทัด, Ctrl+U ตัวพิมพ์เล็ก/ใหญ่, Ctrl+] วงเล็บคู่ ดูตัวอย่างฟอร์มย้ายไปที่ Ctrl+Shift+F4',
        ]],
        ['0.2.20', '2 ธ.ค. 2569', [
            'ย้ายแถบเครื่องมือได้ง่าย: ที่จับกว้างขึ้นทุกขนาดจอ (เดิมบนจอ 200% แคบจนจับแทบไม่โดน) ชี้แล้วเป็นลูกศรสี่ทาง ลากขึ้นไปวางข้างแถบอื่น สลับลำดับในแถว หรือลากลงเป็นแถวใหม่ก็ได้',
        ]],
        ['0.2.19', '2 ธ.ค. 2569', [
            'ตาราง (Grid) เร็วขึ้นมาก: เก็บแถวเองแล้วให้ Windows วาดเฉพาะแถวที่เห็น 100,000 แถวใส่ข้อมูลในราว 0.25 วินาที (เดิมเกิน 30 วินาที) เรียงหรือค้นไม่ถึง 1 วินาที ผลรวมด้านล่างไม่หน่วงแล้ว การจัดกลุ่มเป็นแถวหัวกลุ่มที่คลิกพับและกางได้',
            'ตัวแก้โค้ดลื่นกับไฟล์ยาว: แก้ตรงไหนก็คิดใหม่เฉพาะตรงนั้น ไฟล์ 100,000 บรรทัดพิมพ์ได้ 13-20 มิลลิวินาทีต่อตัวอักษร (เดิม 231)',
            'กราฟบนเว็บและมือถือ: ฟอร์มที่มีกราฟ build เป็นหน้าเว็บได้แล้ว หน้าตาเหมือนบน Windows ทุกอย่าง ชี้แล้วเห็นค่า เพิ่มจุดสดได้',
            'Server Explorer เปิดไฟล์ฐานข้อมูลด้วย phai-sql เครื่องยนต์ฐานข้อมูลของ Phai เอง รวมไฟล์ที่เข้ารหัส และเส้นตารางในธีมมืดไม่สว่างจ้าอีกต่อไป',
        ]],
        ['0.2.18', '1 ธ.ค. 2569', [
            'workspace (.phw): ทุก project ในหน้าต่าง Project มีลูกศรให้กางดูโฟลเดอร์และไฟล์ข้างใน กางเมื่อไรจึงอ่านไฟล์ของ project นั้น workspace ใหญ่จึงยังเปิดเร็ว และเปิด .phj เดี่ยว ๆ หัวต้นไม้ใช้ชื่อจากไฟล์ project',
        ]],
        ['0.2.17', '1 ธ.ค. 2569', [
            'ไฟล์ project (.phj) และ workspace (.phw): ดับเบิลคลิกแล้วเปิดใน Phai Studio ได้เลย .phj บอกชื่อ คำอธิบาย และไฟล์ที่ให้เปิดก่อน .phw รวมหลาย project ไว้ด้วยกันแบบ solution หน้าต่าง Project แสดงทุก project โดย project ที่ทำอยู่กางออก มีเมนู File > Open > Workspace... และ New Project เขียน .phj ให้ทุกครั้ง',
            'ความสามารถใหม่บนฟอร์ม ได้มาจากการสร้าง Phai Database Studio: ตาราง (Grid) แบ่งหน้าได้ด้วย PageSize, กล่องข้อความกลายเป็นตัวแก้โค้ดเมื่อกำหนด language (sql, rust, css, toml) มีสี เลขบรรทัด และเติมคำ, แท็บซ่อนแถบได้แล้วให้โปรแกรมเลือกหน้าเอง, ต้นไม้มี icon, ตัวหนังสือใต้ปุ่มบนแถบเครื่องมือ และหน้าเว็บในฟอร์มส่งข้อความถึงโปรแกรมได้',
            'ธีมและอื่น ๆ: สีในฟอร์มใช้ var(--ชื่อ) ของธีมได้ โปรแกรมเลือกธีมของตัวเองได้ สลับแท็บไม่กระพริบ icon ของฟอร์มคมบนจอที่ขยายสเกล และคำสั่ง phai-studio --gen สร้างโค้ดของฟอร์มโดยไม่ต้องเปิดหน้าต่าง',
        ]],
        ['0.2.16', '25 พ.ย. 2569', [
            'กราฟ (Chart) ใน Toolbox: แท่งตั้ง แท่งนอน เส้น พื้นที่ วงกลม โดนัท และแท่งเทียน วาดจากตารางที่พิมพ์ใน แก้ข้อมูล... เส้นเรียบ สีตามธีมทั้งสว่างและมืด ชี้เมาส์แล้วเห็นค่า และข้อมูลสดด้วย add_point เช่น ราคาที่ขยับทุกวินาที พร้อมคู่มือหน้า กราฟ (Chart)',
            'โปรแกรมที่แจกไม่มีชื่อโฟลเดอร์ในเครื่องคุณ: build แบบ Release และ Publish เปลี่ยนที่อยู่ของโปรเจกต์ ไลบรารี และโฟลเดอร์ผู้ใช้ (C:\Users\ชื่อคุณ) ในไฟล์ .exe เป็นชื่อสั้น และ Publish ตรวจไฟล์ที่ได้ให้อีกรอบ ถ้ายังเหลือจะเตือน',
            'Tools > Disk Space of Builds...: ดูว่างาน build (โฟลเดอร์ target) ของแต่ละโปรเจกต์กินที่เท่าไหร่ build ล่าสุดเมื่อไร อันที่ไม่ได้ build มาเดือนหนึ่งติ๊กไว้ให้ กด OK แล้วได้พื้นที่คืน งาน build กลับมาเองเมื่อ build ครั้งถัดไป',
        ]],
        ['0.2.15', '25 พ.ย. 2569', [
            'New Project แบบใหม่: แม่แบบ 13 แบบแยกเป็นกลุ่ม ค้นหาได้ เห็นภาพโปรแกรมก่อนสร้าง มีโปรแกรมหลายเอกสาร (MDI) หน้าต่างเล็ก โปรแกรมในถาด ข้อมูลลูกค้าในฐานข้อมูล SQLite เข้าสู่ระบบก่อนใช้งาน รายงานพร้อมดูก่อนพิมพ์ แดชบอร์ดผู้ดูแลระบบ แบบ Explorer แบบ Notepad ตัวช่วยทีละขั้น และเกมจับลูกบอลสำหรับโรงเรียน ทุกแบบรันได้ทันที พร้อมคู่มือหน้า "เริ่มจากแม่แบบ"',
            'ก้าวแรกสู่ส่วนเสริม: Tools > Options > Text Editor > Language Servers เพิ่มตัวช่วยภาษาอื่นได้ (เช่น taplo สำหรับ .toml, sqls สำหรับ .sql) ได้ error เติมคำ และ Go To Definition และ Tools > External Tools... เพิ่มโปรแกรมภายนอกลงเมนู Tools ส่งชื่อไฟล์ โฟลเดอร์ หรือข้อความที่เลือกไปให้ได้',
            'แจ้งรุ่นใหม่เอง: ตอนเปิดโปรแกรม Phai Studio ถาม GitHub วันละครั้ง ถ้ามีรุ่นใหม่จะถามว่าจะติดตั้งเลยไหม กดตกลงแล้วดาวน์โหลด ตรวจไฟล์ และติดตั้งให้ ไม่อยากให้ถาม ปิดได้ที่ Tools > Options > Environment > Startup',
            'Help > สนับสนุน Phai Studio... (QR พร้อมเพย์ซ่อนไว้จนกว่าจะกดดู) และลิงก์ไป ชุมชนคนรัก Rust แก้: File > Close Project กดได้เมื่อมีโปรเจกต์เปิดอยู่แม้ไม่มีไฟล์เปิด และ F2 เปิดกล่อง Rename ทีละกล่อง',
        ]],
        ['0.2.14', '24 พ.ย. 2569', [
            'GitHub Copilot ในตัว: แนะนำโค้ดขณะพิมพ์เป็นตัวหนังสือสีเทา กด Tab รับ (Ctrl+→ รับทีละคำ) และแผงผู้ช่วย AI (View > AI Assistant) คุยเรื่องโปรเจกต์ เลือกรุ่นได้ตามที่บัญชีมี เช่น GPT, Claude, Gemini โหมด ลงมือ ให้แก้โค้ดให้ ทุกการแก้ไฟล์ให้กดรับก่อน ใช้บัญชี GitHub ของคุณเอง (Copilot Free ก็ได้) ไม่ต้องมีคีย์ API อีกต่อไป',
            'ตัวแก้โค้ด: พิมพ์จุดแล้วรายการขึ้นเสมอ แม้ rust-analyzer ยังอ่านโปรเจกต์ไม่เสร็จ จำนวน references นับใหม่เมื่อพร้อม เส้นเตือนที่คลุมหลายบรรทัดขีดแค่บรรทัดแรก ตัวไทยในกล่องคำแนะนำขนาดเท่าตัวอังกฤษ และเปิดไฟล์จาก terminal ด้วยที่อยู่แบบย่อได้ถูกต้อง',
            'หน้าตา: ตาราง Properties มีเส้นแบ่งชัดขึ้น แท็บทุกที่มีเส้นข้าง คำอธิบายใต้ Properties ขยายตามข้อความ แถบด้านข้างวาดใหม่ทันทีขณะลากเส้นแบ่ง และกล่องเล็กไม่ลอยทับโปรแกรมอื่นหรือหลุดขอบจอ',
        ]],
        ['0.2.13', '24 พ.ย. 2569', [
            'ช่องใน Properties แก้ตามชนิดของค่า: True/False เลือกจากรายการแทนการเปลี่ยนเมื่อคลิก Icon, BackgroundImage และ Image เปิดหน้าต่างเลือกไฟล์ (ไฟล์นอกโปรเจกต์คัดลอกเข้ามาให้) Font เปิดหน้าต่างเลือกฟอนต์ และ FontFamily, Mask, CustomFormat, Filter มีรายการให้เลือก',
            'กด F5 ครั้งแรกเร็วขึ้นมาก: โปรเจกต์ใหม่ build ไว้ให้เบื้องหลังตั้งแต่เปิดฟอร์ม F5 แรกจากราว 27 วินาทีเหลือราว 1 วินาที และโปรเจกต์ใหม่ build ตัวจริง (Release) เร็วขึ้นราวสองเท่า',
        ]],
        ['0.2.12', '24 พ.ย. 2569', [
            'ไม่กะพริบอีก: Studio และ control ของ Phai วาดเสร็จทั้งภาพก่อนแล้วค่อยขึ้นจอทีเดียว - ตาราง Properties เวลาเลื่อน หน้าออกแบบเวลาแก้หรือย้าย control ปุ่ม แท็บ และพื้นหลังของฟอร์ม รวมถึงโปรแกรมที่สร้างด้วย Phai',
        ]],
        ['0.2.11', '24 พ.ย. 2569', [
            'กล่องคำแนะนำข้างรายการเติมคำ: เรียกอย่างไร ทำอะไร พร้อมตัวอย่าง สำหรับเมธอดของ control ฟอร์ม และฟังก์ชันที่ใช้บ่อย เป็นภาษาไทยเมื่อตั้ง Studio เป็นไทย',
            'เขียนโค้ดง่ายขึ้น: หลัง ( และ , มีรายการให้เลือกเอง ชื่อผิดหรือชนิดผิดมีเส้นหยักทันทีที่หยุดพิมพ์ พิมพ์ MessageBoxButtons. แล้วกลายเป็น :: ให้เอง วงเล็บและเครื่องหมายคำพูดมาเป็นคู่ และอักษรไทยในโค้ดตัวใหญ่เท่าโค้ด',
            'คำสั่งสั้นที่ใช้บ่อย: ui.alert, ui.confirm, ui.prompt, ui.open_file, ui.save_file, ui.choose_folder, to_int, to_float และ now().format("dd/MM/bbbb") ที่ได้ปี พ.ศ.',
            'โปรแกรมที่อยู่ในถาดไอคอนออกแบบเป็นฟอร์มได้ทั้งหมด: เริ่มแบบซ่อน เมนูคลิกขวาซ้อนเมนูย่อย ติ๊กถูก ซ่อน หรือทำเป็นสีจาง และไอคอนกลับมาเองเมื่อ Explorer เริ่มใหม่',
            'หน้าออกแบบเลื่อนได้เมื่อฟอร์มใหญ่กว่าที่ว่าง และแท็บ Events คลิกเลือก ดับเบิลคลิกเขียนเมธอดแล้วไปที่โค้ดนั้น',
        ]],
        ['0.2.10', '23 พ.ย. 2569', [
            'ผู้ช่วย AI (View > AI Assistant): คุยกับ Claude เรื่องโปรเจกต์ โหมด ลงมือ ให้ Claude แก้โค้ดและฟอร์ม build แก้ error รันเทสต์ และดูภาพหน้าจอโปรแกรมเอง ทุกการแก้ไฟล์ให้กดรับหรือไม่รับก่อน (ใช้คีย์ API ของคุณเอง) — ตั้งแต่ 0.2.14 เปลี่ยนเป็น GitHub Copilot',
            'นำเข้าฟอร์มจาก WinForms (Project > Import WinForms Form): เปิดฟอร์มที่ทำใน Visual Studio ทั้ง C# และ VB.NET หน้าตาเหมือนเดิม พร้อมเมนู event รูปและไอคอน แล้วแก้ต่อด้วยลากวาง',
            'Snippet แบบมีช่องกรอก: กด Tab ไปช่องถัดไป มี snippet ของ Phai เช่น msg yesno bg และเพิ่ม snippet ของคุณเองได้',
            'วาง control บน panel ที่มีสีพื้นแล้วไม่หายไปใต้ panel อีก',
        ]],
        ['0.2.9', '23 พ.ย. 2569', [
            'หน้าต่าง About ใหม่: ไอคอน ชื่อและรุ่น ลิงก์เว็บไซต์ ข้อตกลงสัญญาอนุญาต ซอร์สโค้ด และแจ้งปัญหา',
            'About บอกรุ่นของเครื่องมือที่ใช้ร่วมกัน (Rust, Cargo, rust-analyzer, Git, Windows) และปุ่มคัดลอกข้อมูลไว้แนบตอนแจ้งปัญหา',
        ]],
        ['0.2.8', '23 พ.ย. 2569', [
            'ปุ่มตรวจหารุ่นใหม่ (Help และหน้า About): ดาวน์โหลด ตรวจไฟล์ แล้วติดตั้งรุ่นล่าสุดให้',
            'หน้า About ใหม่: ลิงก์เว็บ phai-studio.monrak.net และซอร์สโค้ด คลิกได้',
            'Publish ตั้งไฟล์ที่โปรแกรมเปิดได้ (เช่น .score) ให้มีไอคอนของตัวเองและดับเบิลคลิกแล้วเปิดในโปรแกรม',
            'หน้าตัวติดตั้งแสดงไอคอนของโปรแกรม',
            'สัญญาอนุญาตใหม่: ตัว Phai Studio เป็น PolyForm Perimeter 1.0.1 (ใช้ฟรีทุกงาน รวมทำโปรแกรมขาย แต่ห้ามทำเป็นโปรแกรมที่แข่งกับ Phai Studio) ไลบรารีที่ติดไปกับโปรแกรมของคุณยังเป็น MIT',
        ]],
        ['0.2.7', '23 พ.ย. 2569', [
            'แก้โปรแกรมล้มตอนเปิดหน้าต่าง เมื่อมีช่องเลือก (combo) ที่ยังว่างและสูงกว่าขนาดปกติ',
            'ดับเบิลคลิกไฟล์ .phf ตอน Phai Studio เปิดอยู่ จะเปิดในหน้าต่างเดิม ไม่เปิด Studio ตัวใหม่',
        ]],
        ['0.2.6', '22 พ.ย. 2569', [
            'ไฟล์ฟอร์มใช้นามสกุลสั้นลงเป็น .phf (เดิม .phaiform) ไฟล์เก่ายังเปิดได้ และ Studio ถามว่าจะเปลี่ยนชื่อให้ทั้งโปรเจกต์ไหม (git เก็บประวัติไว้ให้)',
            'ไฟล์ .phf มีไอคอนของตัวเองใน Explorer และดับเบิลคลิกแล้วเปิดใน Phai Studio ทันที',
        ]],
        ['0.2.5', '22 พ.ย. 2569', [
            'วาดเองด้วย event Paint และล้อเมาส์ (MouseWheel) ใช้ได้บนเว็บและมือถือ (PWA) ด้วยคำสั่งชุดเดียวกับบน Windows',
            'panel และ picture รับคีย์บอร์ดเองได้ (KeyDown, KeyPress): คลิกหรือกด Tab เข้าไปแล้วรับปุ่มลูกศรได้เลย',
            'แท็บ แถวในรายการ และ label ค่อย ๆ เปลี่ยนสี (transition) และเคลื่อนไหว (animation) ได้ พร้อมลุคของสถานะ selected',
        ]],
        ['0.2.4', '22 พ.ย. 2569', [
            'คู่มือหน้าใหม่ "ทำตัวติดตั้ง (Publish)": ทีละขั้นตั้งแต่ build จนได้ setup.exe ทุกช่องของหน้าต่าง Publish ตัวติดตั้งทำอะไรบนเครื่องผู้ใช้ สวิตช์ติดตั้งเงียบ และสิ่งที่ควรรู้ก่อนแจก',
            'หน้าต่างที่ถามหลายช่อง (เช่น Publish และ Project Properties) กว้างพอกับข้อความ ไม่ตัดคำทิ้งอีก',
        ]],
        ['0.2.3', '22 พ.ย. 2569', [
            'คู่มือทีละเครื่องมือ: ทุกตัวใน Toolbox และฟอร์ม (43 หน้า) มีไอคอน คำอธิบายภาษาไทย ตัวอย่างโค้ดที่ build ได้จริง และ Method, Properties, Events',
            'กด F1 ในตัวออกแบบ เปิดหน้าคู่มือของ control ที่เลือกอยู่ทันที',
            'คู่มือหน้าตาใหม่: เมนูข้างมีไอคอน พับกลุ่มได้ ค้นหาได้ และปิดเมนูได้',
            'หน้าต่าง Properties ของ component (dialog, ErrorProvider ฯลฯ) แสดงเฉพาะค่าของมันเอง',
        ]],
        ['0.2.2', '22 พ.ย. 2569', [
            'พิสูจน์กับโปรแกรมจริง: หน้าจอทั้ง 7 ของคอนโซล Phai Desk ออกแบบใน Phai Studio แบบลากวาง',
            'วาดเองบนฟอร์มด้วย event Paint (ภาพ ข้อความ เส้น ภาพโปร่งใส) และ event ล้อเมาส์ (MouseWheel)',
            'รายการแบบไอคอนใหญ่/เล็ก จัดคอลัมน์ชิดขวา MessageBox และ dialog ที่อ่านค่าที่กรอกกลับได้ หน้าต่างเต็มจอไม่มีกรอบ',
            'ไอคอนของโปรแกรม: ตั้งใน Project > Properties แล้วไฟล์ exe หน้าต่าง และตัวติดตั้งจาก Publish ได้ไอคอนนั้น',
        ]],
        ['0.2.1', '22 พ.ย. 2569', [
            'ตารางข้อมูล: ตัวกรองแบบ Excel ที่หัวคอลัมน์ ส่งออกเป็น Excel และ PDF และตารางหลัก-ตารางย่อย (master-detail)',
            'ภาพเคลื่อนไหวด้วย CSS (animation และ @keyframes)',
            'เว็บแอป: ตารางที่ผูกฐานข้อมูลใช้บนเว็บได้ผ่านเซิร์ฟเวอร์ข้อมูล มีเมนูคลิกขวาและ tree และเผยแพร่เว็บแอปจาก Phai Studio ได้เลย',
            'บันทึกข้อมูลทั้งชุดในครั้งเดียว (transaction) และหลายคนแก้แถวเดียวกันไม่บันทึกทับกัน',
        ]],
        ['0.2.0', '21 พ.ย. 2569', [
            'ตารางข้อมูลเต็มรูปแบบ: ตั้งค่ารายคอลัมน์ ตัวแก้ค่าในช่อง รูปแบบตัวเลขและวันที่ กฎสี ผลรวม ค้นหา และจัดกลุ่ม',
            'Database Designer: สร้างฐานข้อมูลและออกแบบตารางในหน้าเดียว',
            'ออกแบบเมนูและ toolbar บนฟอร์มได้โดยตรง พร้อม Properties และ Events',
            'ตัวแก้โค้ดครบเครื่อง: sticky scroll, สีวงเล็บ, ชนิดข้อมูลแสดงในบรรทัด, ตัดบรรทัด และเทียบไฟล์',
        ]],
        ['0.1.3', '20 พ.ย. 2569', [
            'เว็บแอป (PWA): ฟอร์มเดิมรันในเบราว์เซอร์และติดตั้งลงมือถือได้ทั้ง Android และ iPhone',
            'control ครบชุด: Properties, Methods และ Events, UserControl, MDI, SplitContainer, การพิมพ์ และ DataBindings',
            'แต่งหน้าตา: แท็บ Style, Theme Editor, ตัวตรวจสด (F12) ในโปรแกรมที่กำลังรัน, เงาและไล่สี',
        ]],
        ['0.1.2', '19 พ.ย. 2569', [
            'โปรแกรมหลายหน้าต่าง (Project > Add Form)',
            'ลากตารางจากฐานข้อมูลลงฟอร์ม ได้ตารางพร้อมปุ่มโหลดและบันทึก',
        ]],
        ['0.1.0', '18 พ.ย. 2569', [
            'รุ่นแรก: ออกแบบฟอร์มแบบลากวาง ตัวแก้โค้ด build รัน ดีบัก Git และทำตัวติดตั้ง พร้อมคู่มือภาษาไทย',
        ]],
    ],
    'dlH' => 'ดาวน์โหลด', 'dlName' => 'Phai Studio (ตัวติดตั้ง)',
    'dlDesc' => 'ไฟล์เดียว มีโปรแกรม ตัวถอนการติดตั้ง และคู่มือภาษาไทยในตัว · ครั้งแรกต้องลง Rust ด้วย (ฟรี ราว 7 GB ดูขั้นตอนใน วิธีติดตั้ง)',
    'dlMeta' => fn ($c) => "รุ่น {$release['version']} · วันที่ {$date}" . ($showCount ? " · ดาวน์โหลดแล้ว " . number_format($c['downloads']) . " ครั้ง" : ''),
    'dlBuilt' => 'ตัวติดตั้ง build จากซอร์สโค้ดโดย GitHub Actions ตรวจสอบได้ทุกขั้น ดูได้ที่ <a href="' . $github . '/releases" rel="noopener">หน้า Releases</a> · เรื่องการเซ็นโค้ด อ่าน <a href="' . $github . '/blob/main/docs/code-signing-policy.md" rel="noopener">นโยบายการเซ็นโค้ด</a>',
    'dlGit' => 'หรือดึงโค้ดล่าสุดจาก GitHub (แจก แก้ และส่ง pull request ได้):',
    'license' => 'ใช้ฟรีทุกงาน รวมถึงทำโปรแกรมขาย · ไลบรารีที่ติดไปกับโปรแกรมของคุณ (phai-ui, phai-data, phai-web) เป็นสัญญาอนุญาต MIT · ตัว Phai Studio เป็น PolyForm Perimeter 1.0.1: ใช้ แก้ และแจกต่อได้ แต่ห้ามนำไปทำเป็นโปรแกรมที่แข่งกับ Phai Studio · ชื่อ Phai Studio และโลโก้ไผ่เป็นของ Monrak Net',
    'quote' => 'เราได้เรียนรู้จากซอฟต์แวร์โอเพนซอร์ส ของผู้อื่นมามาก จึงขอมอบซอฟต์แวร์ตระกูลไผ่ เป็นวิทยาทานแก่ทุกคน ให้ใครก็ได้มาเรียนรู้ ใช้งาน และต่อยอดได้ฟรี',
    'family' => 'ตระกูลไผ่',
    'suite' => [
        ['https://phai-erp.monrak.net/', 'Phai ERP', 'ERP ภาษาไทย จัดซื้อ ขาย คลัง ผลิต บัญชี และภาษีไทย ฟรีและโอเพนซอร์ส'],
        ['https://phai-desk.monrak.net/', 'Phai Desk', 'รีโมทเข้าเครื่อง Windows ในสำนักงาน ดูสเปก โปรแกรมที่ลง และปัญหาของทุกเครื่องจากหน้าเดียว'],
        ['https://phai-suite.monrak.net/', 'Phai Suite', 'แผ่นติดตั้งเซิร์ฟเวอร์สำนักงานสำเร็จรูป ลงครั้งเดียวได้ Phai ERP และ Phai Desk พร้อมใช้'],
        ['https://desktopserver.monrak.net/', 'Monrak Desktop Server', 'Apache, PHP, MySQL บน Windows'],
        ['https://www.monrak.net/', 'Monrak Net', 'มนต์รักที่มีต่ออินเทอร์เน็ต ตั้งแต่ปี 2545 บ้านของซอฟต์แวร์ตระกูลไผ่'],
    ],
] : [
    'title' => 'Phai Studio — build Windows programs in Rust, with screens designed by drag and drop. Free, with its source open to read, and a Thai guide',
    'desc' => 'Phai Studio is a free IDE, its source open to read, for building Windows programs in Rust: drag-and-drop form designer, code editor, debugger, tests and installer in one place. English and Thai interface, with a Thai Rust guide for beginners.',
    'nav' => ['features' => 'Features', 'learn' => 'Thai guide', 'install' => 'Install', 'download' => 'Download'],
    'tag' => 'A gift of knowledge · Source open to read · Free',
    'h1' => 'Build Windows programs in Rust <em>with screens designed by drag and drop</em>',
    'lead' => 'Drag buttons, text boxes and grids onto a form, double-click to write the Rust, press F5 and you have a real Windows program (Rust is installed once, free). A code editor that completes for you, a debugger, tests, Git and an installer maker come with it, in English or Thai, with a Thai Rust guide built in.',
    'btnDownload' => 'Download the installer', 'btnGithub' => 'Code on GitHub', 'btnGuide' => 'Read the guide (Thai)',
    'meta' => fn ($c) => "Version {$release['version']} · {$mb} MB · Windows 10/11 (64-bit) · <b>Downloaded {$c['downloads']} times</b>",
    'learnH' => 'Learn to program, in Thai',
    'learnSub' => 'A Thai guide inside the program, for students and anyone who wants to write their own programs, in two parts: every tool of the Toolbox a page at a time, and Rust from zero - every example really runs.',
    'toolsH' => 'Every tool, a page each', 'toolsSub' => '43 pages, every Toolbox tool and the form: what it is for, code examples, its methods, properties and events - choose a control on the form and press F1 to open its page',
    'rustH' => 'Rust, a lesson at a time', 'rustSub' => '11 lessons from variables to threads, with one on reading the compiler\'s errors',
    'madeH' => 'Made with Phai Studio', 'madeSub' => 'A real program whose every window was designed in Phai Studio, and built, debugged and packaged with it',
    'madeName' => 'The Phai Desk console', 'madeP' => 'Remote support and care for the office\'s computers: all 7 of its windows (the computers, the remote screen, files, chat, this computer\'s software and log) designed by drag and drop in Phai Studio, and its installer made with Publish',
    'madeLink' => 'About Phai Desk',
    'deskShots' => [
        ['desk-main', 'Every computer in the office', 'Phai Desk\'s main window, running (the computers in the picture are sample data)'],
        ['desk-design-software', 'Designing "Software on this computer"', 'The same window in Phai Studio\'s designer'],
        ['phaidesk', 'Software on this computer, running', 'The form designed above, now reading the computer\'s real list'],
        ['desk-design-files', 'Designing "Files"', 'A toolbar, an address box and the list of files'],
        ['desk-files', 'Files, running', 'The files of the computer in care'],
        ['desk-code', 'The code of "Files"', 'This window\'s Rust, open in Phai Studio\'s code editor'],
        ['desk-project', 'The main window in the designer', 'Every one of Phai Desk\'s windows is a form file in one project'],
    ],
    'deskMore' => [
        'desk-main' => ['Green = online, grey = off, red = asking for help', 'Under each icon: the computer\'s name and who is using it', 'Right-click to see its screen, chat or open its files'],
        'desk-design-software' => ['A search box, a label and a grid dragged onto the form', 'The grid shows sample rows while you design', 'All of Phai Desk\'s files in the Project window on the right'],
        'phaidesk' => ['Everything installed, with its version and publisher', 'Type in the search box and the list narrows at once', 'The code that reads the list is Rust in the form\'s own file'],
        'desk-design-files' => ['Up, download, upload and delete on the toolbar', 'The file chooser for uploads sits under the form', 'Everything set in the Properties window'],
        'desk-files' => ['Double-click to open a folder', 'Download, upload and delete', 'The bar at the bottom counts the items'],
        'desk-code' => ['Its look is in files_form_ui.rs, which Phai Studio writes', 'What it does is in files_form.rs, written by hand', 'Reference counts, completion and go to definition, with rust-analyzer'],
        'desk-project' => ['The menu, the toolbar and the list of computers, dragged from the Toolbox', 'Build and Debug from the same menus', 'Publish makes Phai Desk\'s installer'],
    ],
    'demosH' => 'Example programs in the guide', 'demosSub' => '42 small programs, one for each tool, each building as it stands, with its code to change - click to see how it is written',
    'demos' => [
        ['grid', 'Data grid', 'An average, and best first'],
        ['tree', 'Tree view', 'Animals by kind'],
        ['tabs', 'Tabs', 'Change the page from a button'],
        ['calendar', 'Month calendar', 'Choose a day'],
        ['richtext', 'Rich text box', 'Find a word, then save'],
        ['split', 'Split container', 'A bar you can drag'],
        ['list', 'List view', 'Click a pupil'],
        ['progress', 'Progress bar', 'Counting down with a Timer'],
    ],
    'learn' => [
        ['ti-player-play', 'Lessons 1–3', 'Getting started, variables and types, if / loop / match', 'rust-01'],
        ['ti-key', 'Lesson 4', 'Ownership and borrowing, the heart of Rust, in pictures', 'rust-04'],
        ['ti-box', 'Lessons 5–7', 'struct, enum, handling errors, Vec and HashMap', 'rust-05'],
        ['ti-puzzle', 'Lessons 8–9', 'Traits, generics, modules and writing tests', 'rust-08'],
        ['ti-alert-triangle', 'Lesson 10', 'Reading the compiler\'s error messages, and the fixes for the common ones', 'rust-10'],
        ['ti-arrows-split', 'Lesson 11', 'Doing several things at once with threads, safely', 'rust-11'],
    ],
    'tools' => [
        ['form', 'Form', 'Windows, dialogs, asking before closing'],
        ['button', 'Button', 'Click it and something happens'],
        ['edit', 'TextBox', 'Reading and checking what was typed'],
        ['combo', 'ComboBox', 'One choice from a list'],
        ['list', 'ListView', 'A table of rows and columns'],
        ['grid', 'DataGridView', 'Edit in place, sort, export'],
        ['timer', 'Timer', 'Again every second'],
        ['printdocument', 'PrintDocument', 'Draw a page and print it'],
    ],
    'learnBtn' => 'Open the guide', 'learnShot' => 'A program with a Thai interface, made with Phai Studio',
    'featH' => 'From the first form to the installer',
    'featSub' => 'Everything it takes to make a Windows program, in one place',
    'feat' => [
        ['ti-layout-dashboard', 'Form designer', 'Drag buttons, text boxes, grids, menus and toolbars; align and space them; set properties in the Properties window'],
        ['ti-code', 'Code editor', 'Syntax colours, completion, go to definition, find references, rename, formatting and folding, with rust-analyzer'],
        ['ti-table', 'Data grid', 'Edit in the cells, filter from the headings, group, totals, find, master-detail, and export to Excel, PDF and CSV'],
        ['ti-database', 'Databases', 'PostgreSQL, MySQL/MariaDB and SQLite: design tables, run SQL, and bind data to a form without code'],
        ['ti-printer', 'Printed reports', 'Design reports by drag and drop: page headers and footers, groups, totals, a print preview and PDF'],
        ['ti-palette', 'Styled with CSS', 'Colours, borders, rounded corners, shadows, gradients and animation for the whole program from one theme file, with a theme editor'],
        ['ti-device-mobile', 'Web and phones', 'The same forms run in a browser and install on Android and iPhone; publish a web app straight from Phai Studio'],
        ['ti-hammer', 'Build and Publish', 'Debug and Release builds, libraries from crates.io, and Publish to a one-file installer with the program\'s own icon'],
        ['ti-bug', 'Its own debugger', 'Breakpoints, stepping, locals, call stack, threads, memory, disassembly and data breakpoints'],
        ['ti-flask', 'Tests and code coverage', 'Run every test or one, see what passed and failed, and a coloured bar by every line the tests reach'],
        ['ti-git-branch', 'Git', 'Commit, push, pull, branches, file history, blame and a merge conflict editor'],
        ['ti-language', 'English / Thai', 'Switch the interface language at once; the programs you make can be bilingual too, with Thai shown right'],
    ],
    'shotsH' => 'Real screens', 'shotsSub' => 'Taken from real use: a standard Windows look that feels familiar from the start',
    'shots' => [
        ['designer', 'Form designer', 'Drag buttons, text boxes and grids, and set their properties in the Properties window'],
        ['templates', 'Start from a template', 'New Project has 13 templates, from a one-window program to a database, a report and an admin dashboard'],
        ['theme', 'Theme editor', 'Start from a ready theme or set every colour of the screen, and see it before saving'],
        ['help', 'A guide for every tool', 'Every Toolbox control has its own guide page with examples - F1 opens it'],
        ['editor', 'Code editor', 'Syntax colours, reference counts and completion, with rust-analyzer'],
        ['debugger', 'Step by step', 'Stopped at a breakpoint, with every thread of the program'],
        ['breakpoints', 'Breakpoints', 'Conditions and hit counts, ticked on and off from the list'],
        ['memory', 'Memory', 'The memory of the program in hex while it is paused'],
        ['disassembly', 'Disassembly', 'Machine code beside the source lines it comes from'],
        ['tests', 'Tests', 'Run every test or one, and see what passed and failed'],
        ['coverage', 'Code coverage', 'A coloured bar by every line the tests reach, and the ones they miss'],
        ['program', 'What you make', 'A Windows program with a Thai interface, made with Phai Studio'],
    ],
    'shotMore' => [
        'designer' => ['Drag tools from the Toolbox on the left onto the form', 'Choose a control and set it in the Properties window on the right', 'Double-click a control to write what happens when it is used', 'F1 opens the guide page of the chosen control'],
        'templates' => ['Search the templates, listed in groups: basic, general, business, familiar and school', 'See the program you will get before making it', 'Forms, code and Thai words ready - F5 runs it at once', 'Read the code of a template to learn from it'],
        'theme' => ['Click a ready theme at the top to start from it', 'Set each colour: the accent, backgrounds, words', 'See it in the preview on the right before saving', 'A theme is one CSS file for the whole program'],
        'help' => ['Every Toolbox control has its own page: 43 of them', 'What it is for, with a picture of an example program', 'Every example builds as it stands', 'Its methods, properties and events, and a search over the menu'],
        'editor' => ['Rust in syntax colours, easy to read', 'How many times each function and struct is used, above it', 'Completion, go to definition and rename with rust-analyzer', 'Fold the code into parts'],
        'debugger' => ['Click by a line to set a breakpoint (the red dot)', 'F5: the program stops there; the yellow arrow shows the next line', 'Step line by line and watch the variables in the tabs below', 'Locals, Watch, Call Stack and Threads in one place'],
        'breakpoints' => ['Every breakpoint in the project in one list', 'A condition, so it stops only when true, like i == 5', 'Or stop once it has been passed a set number of times', 'Tick them off and on without deleting them'],
        'memory' => ['While the program is paused, its memory in hex', 'Both the numbers and the characters they hold', 'A way to learn how data is really stored'],
        'disassembly' => ['The machine code Rust really made', 'Each part beside the source line it came from', 'See what the code you wrote turns into'],
        'tests' => ['Every #[test] in the project', 'Run them all, or one at a time', 'See at once which passed, which failed, and why'],
        'coverage' => ['Run the tests and measure which lines they reach', 'A coloured bar by each line: reached, or not yet', 'Know where more tests are needed'],
        'program' => ['A real Windows program made with Phai Studio', 'One .exe file, needing only the Visual C++ runtime most computers already have', 'A Thai interface, in full', 'Publish makes its installer'],
    ],
    'phoneH' => 'Phai Studio installs on a Windows computer', 'phoneP' => 'Send this link to your computer to download it; meanwhile the Thai guide reads fine on your phone',
    'phoneShare' => 'Send the link to my computer', 'phoneCopied' => 'Link copied: paste it into a chat or an email to yourself', 'phoneShareText' => 'Phai Studio: Windows programs in Rust, with a Thai guide - open it on a computer to download',
    'statWin' => 'Runs on',
    'statDownloads' => 'Downloads', 'statVersion' => 'Version', 'cta' => 'Download',
    'zoom' => 'Click to see it full size', 'prev' => 'Previous', 'next' => 'Next', 'close' => 'Close',
    'whyH' => 'Why Phai Studio',
    'why' => [
        ['Every feature free, no paid edition', 'Sell the programs you make: the libraries that go with them are MIT'],
        ['Small, fast programs', 'Real Windows programs in one .exe; no large framework to install, only Microsoft\'s Visual C++ runtime, which most computers already have'],
        ['Rust catches mistakes while you write', 'The compiler stops memory and threading mistakes before the program ever runs'],
        ['A familiar layout', 'Menus, toolbars, Toolbox, Properties and Solution where you expect them; ready from the first day'],
        ['Made for beginners', 'Thai interface, a Thai guide with a lesson on reading errors, and a sample project to try'],
        ['Nothing collected about you', 'No telemetry, no sign-up; it goes online only when you ask, such as downloading crates or pushing to Git'],
    ],
    'insH' => 'Install in 3 steps', 'insSub' => 'For Windows 10 or 11, 64-bit · the first time, Rust goes on too (free, once; about 7 GB of disk in all, 15–30 minutes depending on your internet)',
    'ins' => [
        '<b>Download the installer</b> and double-click it; choose where to install and whether to add a desktop shortcut',
        '<b>Install Rust</b> (free) if you do not have it: on the first build Phai Studio takes you to <a href="https://rustup.rs" rel="noopener">rustup.rs</a>; download <code>rustup-init.exe</code> and accept its defaults. It installs the free Microsoft C++ Build Tools for you too',
        '<b>Open Phai Studio</b>, choose "Create a new project" and press F5. Press F1 at any time for the guide',
    ],
    'smart' => 'The first time, Windows may show a blue "Windows protected your PC" screen: Phai Studio is new and has no code-signing certificate yet. Choose <b>More info</b>, then <b>Run anyway</b>. The installer is built from the source on GitHub by machine, every step open to check',
    'uninst' => 'Uninstall it from Settings > Apps like any other program',
    'supH' => 'Learning together', 'supSub' => 'Free: no subscription, no sign-up',
    'selfH' => 'Start on your own', 'selfP' => 'Download, open the guide and follow it lesson by lesson, at your own pace',
    'proH' => 'Help make it better', 'proP' => 'Phai Studio is just starting, and its maker is learning Rust alongside everyone. Found a problem, want something added, or want to help? Just say so',
    'pro' => [
        'Report problems or ask for features on <a href="https://github.com/kirati-ai/phai-studio/issues" rel="noopener">GitHub Issues</a>',
        'Fix the code or the guide and send a pull request',
        'If you like it, star it on GitHub and tell friends who want to learn to program',
        'Want to talk about anything else, or need a hand? Say hello to <a href="https://www.monrak.net/">Monrak Net</a>',
    ],
    'contact' => 'Talk to Monrak Net',
    'histH' => "What's new",
    'histSub' => 'The main features each release added (every change is in the <a href="' . $github . '/commits/main" rel="noopener">history on GitHub</a>)',
    'hist' => [
        ['0.2.24', '6 Dec 2026', [
            'Web pages in a program are drawn by Phai\'s own web engine (Phai Web Runtime), installed once for every program, with no need for a browser on the computer; the browser control works as before without a change in code, and Publish carries its setup when a program shows web pages (tried on Windows; Phai Web Runtime\'s setup will be offered later)',
            'Build > Run as App: a web program opens in a window of its own, with its name and icon',
            'Thai numbers in lists and reports: ๑ ๒ ๓, ก ข ค, roman numerals and more, as CSS Counter Styles defines them - a report\'s footer can say "หน้า {page:thai} จาก {pages:thai}"',
            'More in Phai OS forms: a dock whose icons swell under the pointer and windows that pour into their icon, combos, lists of thin rows with columns and a "…" menu for each row, choice buttons lit when chosen, an eye to show a password, a project\'s own set of cursors, and no bold',
            'Installer fixed: a project with a chart did not build because the chart\'s library was missing',
        ]],
        ['0.2.23', '5 Dec 2026', [
            'Phai Studio in blue - its windows, logo, program icon and file icons - apart from the programs it makes, which stay Phai green; the form being designed, the Preview and the Theme Editor show the project\'s theme, as the program will run',
            'phai-ui: a window can have a theme of its own (theme::set_for_window), such as a preview inside a program of another look',
        ]],
        ['0.2.22', '5 Dec 2026', [
            'Design Phai OS\'s screens in Studio: a form with platform = "phai" is drawn in water-drop glass in the designer as on the real machine - buttons, Thai text boxes, browser-style tabs, menus, lists, document pages, password boxes, light and dark themes, two languages - and a project\'s SVG icons can be imported (Project > Import icons)',
            'Programs made with Studio get Help > Check for Updates of their own, an installer that lets people choose the kinds of file the program opens, and menu shortcuts (such as F5) that work in every program',
            'Database files are opened by phai-sql, Phai\'s own database engine, by default (encrypted ones too)',
        ]],
        ['0.2.21', '2 Dec 2026', [
            'Shortcuts as Visual Studio\'s: F4 for Properties, F7/Shift+F7 between code and designer, Ctrl+F4 to close a tab, Ctrl+- to go back, Ctrl+Break to cancel a build, Ctrl+Shift+F5 to restart debugging; in the code editor Ctrl+L cuts the line, Ctrl+Enter opens one, Ctrl+U changes case, Ctrl+] goes to the matching bracket. Preview moved to Ctrl+Shift+F4',
        ]],
        ['0.2.20', '2 Dec 2026', [
            'Toolbars easy to move: a wider grip at any screen scale (at 200% it was too narrow to catch), the four-way cursor over it; drag a bar up beside another, along its row, or down onto a row of its own',
        ]],
        ['0.2.19', '2 Dec 2026', [
            'A much faster Grid: it keeps its rows itself and Windows draws only those in sight - 100,000 rows go in in about 0.25 s (over 30 s before), sort or find in under a second, the totals below no longer slow it; grouping shows heading rows a click folds and opens',
            'The code editor stays smooth in a long file: an edit is worked out again only where it was made - 13-20 ms a key in a 100,000-line file (231 ms before)',
            'Charts on the web and on phones: a form with a chart now builds for the browser, looking exactly as on Windows, its values under the finger or mouse, points added live',
            'Server Explorer opens database files with phai-sql, Phai\'s own database engine, encrypted ones too; and grid lines no longer glare in the dark theme',
        ]],
        ['0.2.18', '1 Dec 2026', [
            'Workspaces (.phw): every project in Project has its arrow to open it out to its folders and files, read when opened, so a large workspace still opens at once; a .phj opened alone heads its tree with the project file\'s name',
        ]],
        ['0.2.17', '1 Dec 2026', [
            'Project files (.phj) and workspaces (.phw): a double-click opens them in Phai Studio. A .phj says the project\'s name, what it is and what opens first; a .phw puts several projects together, as a solution does - Project shows them all, the one you work in opened out. File > Open > Workspace..., and New Project writes a .phj every time',
            'New on forms, from building Phai Database Studio: a Grid in pages (PageSize); a text box that becomes a code editor when given a language (sql, rust, css, toml), with colours, line numbers and completion; tabs without their strip, the program choosing the page; a tree with icons; words under a toolbar\'s icons; and a web page on a form that sends messages to the program',
            'Themes and more: a form\'s colours can be the theme\'s var(--name), a program can choose its own theme, tabs switch without flicker, a form\'s icon is sharp on a scaled screen, and phai-studio --gen writes a form\'s code without opening a window',
        ]],
        ['0.2.16', '25 Nov 2026', [
            'A Chart in the Toolbox: columns, bars, lines, areas, a pie, a doughnut or candlesticks of a table typed in Edit Data... - smooth lines, the theme\'s colours light or dark, the values when the mouse is over it, and live data with add_point, such as a price that moves every second. With a new guide page, Chart',
            'Programs you hand out no longer name your folders: a Release build and Publish give the project, the libraries and your user folder (C:\Users\you) short names inside the .exe, and Publish reads the finished program again and warns if any is left',
            'Tools > Disk Space of Builds...: how much room each project\'s builds (its target folder) take and when it was last built, those not built for a month ticked - OK gives the space back; the builds come back on the next build',
        ]],
        ['0.2.15', '25 Nov 2026', [
            'A new New Project: 13 templates in groups, searchable, each with a picture of the program it makes - child forms (MDI), a small dialog, a tray program, customers in a SQLite database, sign in first, a report with print preview, an admin dashboard, Explorer-style, Notepad-style, a step-by-step wizard and a timer game for schools; each runs at once, with a new guide page, Start from a template',
            'A first step toward extensions: Tools > Options > Text Editor > Language Servers adds help for other languages (taplo for .toml, sqls for .sql...) - errors, completion and Go To Definition - and Tools > External Tools... puts your own tools on the Tools menu, handed the file, its folder or the selected text',
            'Told of a new version: as it starts, Phai Studio asks GitHub once a day and, when a newer one is out, asks whether to install it now - Yes downloads, checks and installs it. Tools > Options > Environment > Startup turns it off',
            'Help > Support Phai Studio... (the PromptPay QR code hidden until you ask for it) and a link to the Rust Lovers Community. Fixed: File > Close Project works with a project shown and no file open, and F2 opens one Rename box at a time',
        ]],
        ['0.2.14', '24 Nov 2026', [
            'GitHub Copilot built in: code suggested in grey as you type, Tab takes it (Ctrl+Right a word) - and the AI Assistant (View > AI Assistant) to talk about the project with the models your account offers, such as GPT, Claude and Gemini; in Act mode it edits the code, every change yours to accept first. Your own GitHub account (Copilot Free is enough), no API key any more',
            'The code editor: the list after a dot always comes, even while rust-analyzer still reads the project; references counted again once it is ready; a warning over many lines underlined on its first line only; Thai in the tips as large as the English beside it; a file named from a terminal by a short path opened right',
            'The look: lines you can follow in the Properties grid, a line beside every tab, the help under Properties as tall as its words, side panes painted at once while a splitter is dragged, and small popups no longer over other programs or off the screen',
        ]],
        ['0.2.13', '24 Nov 2026', [
            'Each property edited as its value wants: True and False chosen from a list rather than flipped by a click - Icon, BackgroundImage and Image chosen with the Open box, a file from outside the project copied in - Font from the Font dialog - lists for FontFamily, Mask, CustomFormat and Filter',
            'A much faster first F5: a new project is built in the background as soon as its form opens, so the first run takes about a second rather than about 27 - and a new project builds for release in about half the time',
        ]],
        ['0.2.12', '24 Nov 2026', [
            'No more flicker: Phai Studio and Phai\'s controls draw the whole picture first and put it on the screen at once - the Properties grid as it scrolls, the designer as controls are changed or moved, buttons, tabs and a form\'s background, in the programs made with Phai too',
        ]],
        ['0.2.11', '24 Nov 2026', [
            'A guide beside the completion list: how the chosen item is called, what it does and an example, for the methods of every control and of the form, and the everyday functions - in Thai when Phai Studio is',
            'Easier code: choices open by themselves after ( and , - a wrong name or type gets its wavy line as soon as typing rests - MessageBoxButtons. becomes :: as typed - brackets and quotes come in pairs - Thai in the code as large as the code',
            'Short everyday calls: ui.alert, ui.confirm, ui.prompt, ui.open_file, ui.save_file, ui.choose_folder, to_int, to_float and now().format("dd/MM/bbbb") with the Buddhist year',
            'A tray program designed entirely as a form: it starts hidden, its context menu nests and its items are ticked, hidden or greyed, and its icon comes back when Explorer restarts',
            'The designer scrolls a form larger than the room; the Events tab chooses with a click and writes the method with a double-click, going to it',
        ]],
        ['0.2.10', '23 Nov 2026', [
            'An AI assistant (View > AI Assistant): talk to Claude about the project; in Act mode Claude edits code and forms, builds and fixes errors, runs the tests and looks at the running program - every change to a file is yours to accept or decline (your own API key) - since 0.2.14 GitHub Copilot instead',
            'Import WinForms forms (Project > Import WinForms Form): a form made in Visual Studio, C# or VB.NET, opens looking as it did, with its menus, events, pictures and icon, to go on with by drag and drop',
            'Snippets with fields to fill in: Tab to the next; Phai\'s own such as msg, yesno, bg, and snippets of your own',
            'A control put on a coloured panel no longer disappears under it',
        ]],
        ['0.2.9', '23 Nov 2026', [
            'A new About window: icon, name and version, links to the website, the license terms, the source code and the issues',
            'About lists the versions of the tools Phai Studio works with (Rust, Cargo, rust-analyzer, Git, Windows), copied in one click for a problem report',
        ]],
        ['0.2.8', '23 Nov 2026', [
            'Check for updates (Help and About): the newest version downloaded, checked and installed',
            'A new About: links to phai-studio.monrak.net and the source code',
            'Publish sets the files a program opens (.score, say): their own icon in Explorer, opened in the program on a double-click',
            'The setup shows the program\'s icon',
            'New license: Phai Studio itself is PolyForm Perimeter 1.0.1 (free for any work, programs you sell included, but not for a product that competes with Phai Studio); the libraries that go into your programs stay MIT',
        ]],
        ['0.2.7', '23 Nov 2026', [
            'Fixed a crash when a window opens with an empty drop-down list taller than its normal size',
            'A .phf file double-clicked while Phai Studio is open opens in that window instead of a second Phai Studio',
        ]],
        ['0.2.6', '22 Nov 2026', [
            'Form files have a shorter name, .phf (they were .phaiform): older ones still open, and Studio offers to rename a whole project\'s forms (git keeps their history)',
            '.phf files have their own icon in Explorer and open in Phai Studio on a double-click',
        ]],
        ['0.2.5', '22 Nov 2026', [
            'Drawing with the Paint event and the mouse wheel (MouseWheel) work on the web and on phones (PWA) too, with the same calls as on Windows',
            'A panel or picture takes the keyboard itself (KeyDown, KeyPress): click it or Tab to it and the arrow keys are its own',
            'Tabs, the rows of a list and labels change colour smoothly (transition) and move (animation), and have a look of their own when selected',
        ]],
        ['0.2.4', '22 Nov 2026', [
            'A new guide page, "Making an installer (Publish)": step by step from the build to setup.exe, every field of the Publish window, what the setup does on the user\'s computer, its silent switches, and what to know before handing it out',
            'Windows that ask several things (Publish, Project Properties and others) as wide as their words: nothing cut off any more',
        ]],
        ['0.2.3', '22 Nov 2026', [
            'A guide page for every Toolbox tool and the form (43 pages): its icon, what it is, examples that build, and its methods, properties and events',
            'F1 in the designer opens the guide page of the chosen control',
            'A new look for the guide: a sidebar with icons, folding groups, search, and a button to put it away',
            'The Properties pane shows a component (a dialog, an ErrorProvider…) only its own settings',
        ]],
        ['0.2.2', '22 Nov 2026', [
            'Proved on a real program: all 7 windows of the Phai Desk console designed in Phai Studio by drag and drop',
            'Draw on a form with the Paint event (pictures, text, lines, see-through images) and the MouseWheel event',
            'Lists with large and small icons, right-aligned columns, MessageBox, dialogs that hand back what was typed, and frameless full-screen windows',
            'A program\'s own icon: set it in Project > Properties and the exe, its windows and the setup from Publish all carry it',
        ]],
        ['0.2.1', '22 Nov 2026', [
            'Data grid: Excel-style filters on the headings, export to Excel and PDF, and master-detail grids',
            'CSS animation (animation and @keyframes)',
            'Web apps: grids bound to a database work on the web through a data server, with context menus and trees, and web apps publish straight from Phai Studio',
            'Saving is one transaction, and two people editing the same row no longer overwrite each other',
        ]],
        ['0.2.0', '21 Nov 2026', [
            'A full data grid: per-column settings, in-cell editors, number and date formats, colour rules, totals, find and grouping',
            'Database Designer: make databases and design their tables in one place',
            'Menus and toolbars designed right on the form, with their properties and events',
            'A full code editor: sticky scroll, bracket colours, inline type hints, word wrap and file compare',
        ]],
        ['0.1.3', '20 Nov 2026', [
            'Web apps (PWA): the same forms run in a browser and install on Android and iPhone',
            "A full set of controls: properties, methods and events, UserControl, MDI, SplitContainer, printing and DataBindings",
            'Styling: the Style tab, the Theme Editor, a live inspector (F12) in the running program, shadows and gradients',
        ]],
        ['0.1.2', '19 Nov 2026', [
            'Programs with several windows (Project > Add Form)',
            'A database table dragged onto a form becomes a grid with Reload and Save',
        ]],
        ['0.1.0', '18 Nov 2026', [
            'The first release: drag-and-drop form design, a code editor, build, run, debug, Git and installers, with a Thai guide',
        ]],
    ],
    'dlH' => 'Download', 'dlName' => 'Phai Studio (installer)',
    'dlDesc' => 'One file with the program, its uninstaller and the Thai guide · the first time, Rust goes on too (free, about 7 GB; see Install)',
    'dlMeta' => fn ($c) => "Version {$release['version']} · {$date}" . ($showCount ? " · Downloaded " . number_format($c['downloads']) . " times" : ''),
    'dlBuilt' => 'The installer is built from source by GitHub Actions, every step open to check, on the <a href="' . $github . '/releases" rel="noopener">Releases page</a> · on code signing, see the <a href="' . $github . '/blob/main/docs/code-signing-policy.md" rel="noopener">code signing policy</a>',
    'dlGit' => 'Or get the latest code from GitHub (share it, change it, send pull requests):',
    'license' => 'Free for any work, programs you sell included · The libraries that go into your programs (phai-ui, phai-data, phai-web) are MIT · Phai Studio itself is PolyForm Perimeter 1.0.1: use it, change it and pass it on, but not to make a product that competes with Phai Studio · The Phai Studio name and bamboo logo are Monrak Net\'s',
    'quote' => 'We have learned a great deal from other people\'s open-source software, so we give the Phai family of software to everyone as a gift of knowledge: anyone may learn from it, use it and build on it, free.',
    'family' => 'The Phai family',
    'suite' => [
        ['https://phai-erp.monrak.net/', 'Phai ERP', 'A Thai ERP: purchasing, sales, inventory, production, accounting and Thai tax, free and open source'],
        ['https://phai-desk.monrak.net/', 'Phai Desk', 'Remote into the office\'s Windows computers and see every machine\'s specs, programs and problems from one page'],
        ['https://phai-suite.monrak.net/', 'Phai Suite', 'A ready-made office server disc: install once and Phai ERP and Phai Desk are ready'],
        ['https://desktopserver.monrak.net/', 'Monrak Desktop Server', 'Apache, PHP and MySQL on Windows'],
        ['https://www.monrak.net/', 'Monrak Net', 'A love of the internet since 2002, and the home of the Phai family'],
    ],
];
/** A slider of screenshots on the left, and beside it what the one showing is: its number, name, line and points. */
function gallery(array $T, array $shots, array $more, string $group, string $after = ''): string
{
    ob_start(); ?>
        <div class="gallery">
            <div class="slider">
                <div class="slides">
                    <?php foreach ($shots as $i => [$f, $h, $p]): ?>
                        <a class="slide" href="<?= v("shots/$f.jpg") ?>" data-gallery="<?= $group ?>" data-caption="<?= e("$h — $p") ?>" data-h="<?= e($h) ?>" data-p="<?= e($p) ?>" data-more="<?= e(json_encode($more[$f] ?? [], JSON_UNESCAPED_UNICODE)) ?>"><img src="<?= v("shots/$f.jpg") ?>" alt="<?= e($h) ?>" width="1432" height="969" loading="<?= $i ? 'lazy' : 'eager' ?>"></a>
                    <?php endforeach ?>
                </div>
                <button type="button" class="nav-btn sl-prev" aria-label="<?= e($T['prev']) ?>"><i class="ti ti-chevron-left"></i></button>
                <button type="button" class="nav-btn sl-next" aria-label="<?= e($T['next']) ?>"><i class="ti ti-chevron-right"></i></button>
                <span class="zoom"><i class="ti ti-photo"></i> <?= e($T['zoom']) ?></span>
            </div>
            <div class="shot-info" aria-live="polite">
                <span class="shot-n"><b>01</b> / <?= sprintf('%02d', count($shots)) ?></span>
                <h3><?= e($shots[0][1]) ?></h3>
                <p><?= e($shots[0][2]) ?></p>
                <ul><?php foreach ($more[$shots[0][0]] ?? [] as $m): ?><li><?= e($m) ?></li><?php endforeach ?></ul>
                <?= $after ?>
            </div>
        </div>
<?php return ob_get_clean();
}

$base = 'https://phai-studio.monrak.net/';
?><!doctype html>
<html lang="<?= $lang ?>">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title><?= e($T['title']) ?></title>
    <meta name="description" content="<?= e($T['desc']) ?>">
    <link rel="canonical" href="<?= $base ?>">
    <link rel="alternate" hreflang="th" href="<?= $base ?>?lang=th">
    <link rel="alternate" hreflang="en" href="<?= $base ?>?lang=en">
    <meta property="og:title" content="Phai Studio">
    <meta property="og:description" content="<?= e($T['desc']) ?>">
    <meta property="og:type" content="website">
    <meta property="og:image" content="<?= $base ?>assets/shots/designer.jpg">
    <link rel="icon" href="<?= v('logo.svg') ?>" type="image/svg+xml">
    <link rel="stylesheet" href="<?= v('tabler-icons/tabler-icons.min.css') ?>">
    <link rel="stylesheet" href="<?= v('site.css') ?>">
</head>
<body>
<div id="grid-bg" aria-hidden="true"></div>

<header class="top">
    <div class="wrap top-row">
        <a class="brand" href="<?= $B ?>"><img src="<?= v('logo.svg') ?>" alt="" width="34" height="34"><span><small>MONRAK</small><b>Phai Studio</b></span></a>
        <nav class="nav">
            <a class="hide-sm" href="#screens"><i class="ti ti-device-desktop"></i> <?= e($T['shotsH']) ?></a>
            <a class="hide-sm" href="#learn"><i class="ti ti-book"></i> <?= e($T['nav']['learn']) ?></a>
            <a class="hide-sm" href="#features"><i class="ti ti-sparkles"></i> <?= e($T['nav']['features']) ?></a>
            <a class="hide-sm" href="#install"><i class="ti ti-package"></i> <?= e($T['nav']['install']) ?></a>
            <a class="hide-sm" href="#history"><i class="ti ti-history"></i> <?= e($T['histH']) ?></a>
            <a class="hide-sm" href="<?= $B ?>board"><i class="ti ti-messages"></i> <?= $th ? 'ชุมชนคนรัก Rust' : 'Rust Community' ?></a>
            <a class="lang" href="?lang=<?= $th ? 'en' : 'th' ?>"><i class="ti ti-world"></i> <?= $th ? 'EN' : 'ไทย' ?></a>
            <a class="cta" href="#download"><?= e($T['cta']) ?> <i class="ti ti-arrow-right"></i></a>
        </nav>
    </div>
</header>

<main>
<section class="hero">
    <div class="wrap hero-row">
        <div>
            <span class="label"><i class="ti ti-bolt"></i> <?= e($T['tag']) ?></span>
            <h1><?= $T['h1'] ?></h1>
            <p class="lead"><?= e($T['lead']) ?></p>
            <?php if ($phone): ?><p class="phone-note"><i class="ti ti-device-desktop"></i><span><b><?= e($T['phoneH']) ?></b><?= e($T['phoneP']) ?></span></p><?php endif ?>
            <div class="actions">
                <?php if ($phone): ?><button type="button" class="btn btn-primary js-share" data-url="https://phai-studio.monrak.net/#download" data-text="<?= e($T['phoneShareText']) ?>" data-done="<?= e($T['phoneCopied']) ?>"><i class="ti ti-send"></i> <?= e($T['phoneShare']) ?></button><?php else: ?><a class="btn btn-primary" href="<?= $B ?>download/setup" rel="nofollow"><i class="ti ti-download"></i> <?= e($T['btnDownload']) ?></a><?php endif ?>
                <a class="btn btn-ghost" href="<?= $B ?>help/" target="_blank" rel="noopener"><i class="ti ti-book"></i> <?= e($T['btnGuide']) ?></a>
                <a class="btn btn-ghost" href="<?= $github ?>" rel="noopener"><i class="ti ti-brand-github"></i> GitHub</a>
            </div>
            <div class="stats">
                <?php if ($showCount): ?><div><small><?= e($T['statDownloads']) ?></small><b><?= number_format($c['downloads']) ?></b></div><?php endif ?>
                <div><small><?= e($T['statWin']) ?></small><b>Windows</b></div>
                <div><small><?= e($T['statVersion']) ?></small><b><?= e($release['version']) ?></b></div>
            </div>
        </div>
        <div class="hero-art" aria-hidden="true"><img src="<?= v('logo.svg') ?>" alt="" width="300" height="300"></div>
    </div>
</section>

<section id="screens" class="section tint">
    <div class="wrap">
        <span class="label">Real screens</span>
        <h2><?= e($T['shotsH']) ?></h2>
        <p class="sub"><?= e($T['shotsSub']) ?></p>
        <?= gallery($T, $T['shots'], $T['shotMore'], 'screens') ?>
    </div>
</section>

<section id="learn" class="section">
    <div class="wrap">
        <span class="label">Learn in Thai</span>
        <h2><?= e($T['learnH']) ?></h2>
        <p class="sub"><?= e($T['learnSub']) ?></p>
        <h3 class="part"><i class="ti ti-tools"></i> <?= e($T['toolsH']) ?></h3>
        <p class="muted"><?= e($T['toolsSub']) ?></p>
        <div class="grid g4">
            <?php foreach ($T['tools'] as [$tag, $b, $s]): ?>
                <a class="card lesson tool" href="<?= $B ?>help/ctl-<?= $tag ?>.html" target="_blank" rel="noopener"><div class="icon"><img src="<?= $B ?>help/icons/<?= $tag ?>.png" alt="" width="26" height="26"></div><b><?= e($b) ?></b><p><?= e($s) ?></p></a>
            <?php endforeach ?>
        </div>
        <h3 class="part mt"><i class="ti ti-brand-rust"></i> <?= e($T['rustH']) ?></h3>
        <p class="muted"><?= e($T['rustSub']) ?></p>
        <div class="grid g3">
            <?php foreach ($T['learn'] as [$icon, $b, $s, $page]): ?>
                <a class="card lesson" href="<?= $B ?>help/<?= $page ?>.html" target="_blank" rel="noopener"><div class="icon"><i class="ti <?= $icon ?>"></i></div><b><?= e($b) ?></b><p><?= e($s) ?></p></a>
            <?php endforeach ?>
        </div>
        <p class="mt"><a class="btn btn-primary" href="<?= $B ?>help/" target="_blank" rel="noopener"><i class="ti ti-book"></i> <?= e($T['learnBtn']) ?></a></p>
    </div>
</section>

<section id="made" class="section tint">
    <div class="wrap">
        <span class="label">Made with Phai Studio</span>
        <h2><?= e($T['madeH']) ?></h2>
        <p class="sub"><?= e($T['madeSub']) ?></p>
        <p class="made-lead"><b><?= e($T['madeName']) ?></b> - <?= e($T['madeP']) ?></p>
        <?= gallery($T, $T['deskShots'], $T['deskMore'], 'desk', '<p class="mt"><a class="btn btn-ghost" href="https://phai-desk.monrak.net/" target="_blank" rel="noopener"><i class="ti ti-external-link"></i> ' . e($T['madeLink']) . '</a></p>') ?>
        <h3 class="part mt"><i class="ti ti-apps"></i> <?= e($T['demosH']) ?></h3>
        <p class="muted"><?= e($T['demosSub']) ?></p>
        <div class="grid g4 demos">
            <?php foreach ($T['demos'] as [$tag, $b, $dc]): ?>
                <a class="card demo" href="<?= $B ?>help/ctl-<?= $tag ?>.html" target="_blank" rel="noopener"><span class="demo-shot"><img src="<?= $B ?>help/img/ctl-<?= $tag ?>.png" alt="<?= e($b) ?>" loading="lazy"></span><b><?= e($b) ?></b><small><?= e($dc) ?></small></a>
            <?php endforeach ?>
        </div>
    </div>
</section>

<section id="features" class="section tint">
    <div class="wrap">
        <span class="label">Features</span>
        <h2><?= e($T['featH']) ?></h2>
        <p class="sub"><?= e($T['featSub']) ?></p>
        <div class="grid g3">
            <?php foreach ($T['feat'] as [$icon, $h, $p]): ?>
                <article class="card"><div class="icon"><i class="ti <?= $icon ?>"></i></div><h3><?= e($h) ?></h3><p><?= e($p) ?></p></article>
            <?php endforeach ?>
        </div>
    </div>
</section>

<section class="section">
    <div class="wrap">
        <span class="label">Why Phai Studio</span>
        <h2><?= e($T['whyH']) ?></h2>
        <div class="grid g3 mt">
            <?php foreach ($T['why'] as [$b, $s]): ?>
                <article class="card row"><div class="icon"><i class="ti ti-check"></i></div><div><h3><?= e($b) ?></h3><p><?= e($s) ?></p></div></article>
            <?php endforeach ?>
        </div>
    </div>
</section>

<section id="install" class="section tint">
    <div class="wrap">
        <span class="label">Install</span>
        <h2><?= e($T['insH']) ?></h2>
        <p class="sub"><?= e($T['insSub']) ?></p>
        <div class="grid g3">
            <?php foreach ($T['ins'] as $i => $s): ?>
                <article class="card step"><span class="num"><?= $i + 1 ?></span><p><?= $s ?></p></article>
            <?php endforeach ?>
        </div>
        <p class="note mt"><i class="ti ti-shield-exclamation"></i> <?= $T['smart'] ?></p>
        <p class="note"><i class="ti ti-trash"></i> <?= e($T['uninst']) ?></p>
    </div>
</section>

<section id="support" class="section">
    <div class="wrap">
        <span class="label">Learning together</span>
        <h2><?= e($T['supH']) ?></h2>
        <p class="sub"><?= e($T['supSub']) ?></p>
        <div class="grid g2">
            <article class="card"><div class="icon"><i class="ti ti-book"></i></div><h3><?= e($T['selfH']) ?></h3><p><?= e($T['selfP']) ?></p>
                <p class="mt"><?php if ($phone): ?><button type="button" class="btn btn-ghost js-share" data-url="https://phai-studio.monrak.net/#download" data-text="<?= e($T['phoneShareText']) ?>" data-done="<?= e($T['phoneCopied']) ?>"><i class="ti ti-send"></i> <?= e($T['phoneShare']) ?></button><?php else: ?><a class="btn btn-ghost" href="<?= $B ?>download/setup" rel="nofollow"><i class="ti ti-download"></i> <?= e($T['btnDownload']) ?></a><?php endif ?></p></article>
            <article class="card main"><div class="icon"><i class="ti ti-users"></i></div><h3><?= e($T['proH']) ?></h3><p><?= e($T['proP']) ?></p>
                <ul class="muted"><?php foreach ($T['pro'] as $s): ?><li><?= $s ?></li><?php endforeach ?></ul></article>
        </div>
        <h3 class="mt"><?= e($T['contact']) ?></h3>
        <div class="contacts">
            <a class="card contact line" href="https://line.me/ti/p/~fahroong55" target="_blank" rel="noopener"><div class="icon"><i class="ti ti-brand-line"></i></div><span><b>LINE</b><small>fahroong55</small></span></a>
            <a class="card contact fb" href="https://www.facebook.com/defahroong" target="_blank" rel="noopener"><div class="icon"><i class="ti ti-brand-facebook"></i></div><span><b>Facebook</b><small>defahroong</small></span></a>
            <a class="card contact mail" href="mailto:defahroong@hotmail.com"><div class="icon"><i class="ti ti-mail"></i></div><span><b>Email</b><small>defahroong@hotmail.com</small></span></a>
        </div>
    </div>
</section>

<section id="download" class="section tint">
    <div class="wrap">
        <span class="label">Download</span>
        <h2><?= e($T['dlH']) ?></h2>
        <div class="card main file mt">
            <div>
                <h3><?= e($T['dlName']) ?></h3>
                <p><?= e($T['dlDesc']) ?></p>
                <details><summary><code><?= e($release['file']) ?></code></summary><?php if ($release['sha256']): ?><small>SHA-256 <code class="sha"><?= e($release['sha256']) ?></code></small><?php endif ?></details>
            </div>
            <?php if ($phone): ?><button type="button" class="btn btn-primary js-share" data-url="https://phai-studio.monrak.net/#download" data-text="<?= e($T['phoneShareText']) ?>" data-done="<?= e($T['phoneCopied']) ?>"><i class="ti ti-send"></i> <?= e($T['phoneShare']) ?></button><?php else: ?><a class="btn btn-primary" href="<?= $B ?>download/setup" rel="nofollow"><i class="ti ti-download"></i> <?= $mb ?> MB</a><?php endif ?>
        </div>
        <p class="note mt"><?= $T['dlMeta']($c) ?></p>
        <p class="note"><i class="ti ti-brand-github"></i> <?= $T['dlBuilt'] ?></p>
        <p class="note mt"><?= e($T['dlGit']) ?></p>
        <pre><code>git clone https://github.com/kirati-ai/phai-studio.git</code></pre>
    </div>
</section>

<section id="history" class="section">
    <div class="wrap">
        <span class="label">Releases</span>
        <h2><?= e($T['histH']) ?></h2>
        <p class="sub"><?= $T['histSub'] ?></p>
        <div class="history">
            <?php foreach ($T['hist'] as [$ver, $when, $items]): ?>
                <article class="card release"><h3><?= e($ver) ?> <small><?= e($when) ?></small></h3>
                    <ul class="muted"><?php foreach ($items as $it): ?><li><?= e($it) ?></li><?php endforeach ?></ul></article>
            <?php endforeach ?>
        </div>
    </div>
</section>
</main>

<footer class="foot">
    <div class="wrap">
        <span class="label"><a href="<?= e($github) ?>/blob/main/LICENSE" rel="noopener">License</a></span>
        <p class="note"><?= e($T['license']) ?></p>
        <blockquote><?= e($T['quote']) ?></blockquote>
        <h3><?= e($T['family']) ?></h3>
        <div class="grid g3 family">
            <?php foreach ($T['suite'] as [$href, $b, $s]): ?>
                <a class="card" href="<?= $href ?>"><b><?= e($b) ?></b><span><?= e($s) ?></span></a>
            <?php endforeach ?>
        </div>
        <p class="copy">© 2026 <a href="https://www.monrak.net/">Monrak Net</a> · <?= $th ? 'ทำด้วยความรักในอินเทอร์เน็ต' : 'made with a love of the internet' ?></p>
    </div>
</footer>

<div class="lightbox" id="lightbox" hidden>
    <button type="button" class="lb-close" aria-label="<?= e($T['close']) ?>"><i class="ti ti-x"></i></button>
    <button type="button" class="lb-prev" aria-label="<?= e($T['prev']) ?>"><i class="ti ti-chevron-left"></i></button>
    <button type="button" class="lb-next" aria-label="<?= e($T['next']) ?>"><i class="ti ti-chevron-right"></i></button>
    <div class="lb-stage"><img alt=""></div>
    <p class="lb-caption"></p>
</div>

<script src="<?= v('thai-wrap.js') ?>"></script>
<script src="<?= v('site.js') ?>"></script>
<script>
// A visitor is counted once a person does something on the page - moves the mouse, scrolls,
// touches or types - not when a monitoring robot only opens it.
(() => {
    let done = false;
    const seen = () => {
        if (done) return;
        done = true;
        ['pointermove', 'scroll', 'touchstart', 'keydown'].forEach((e) => removeEventListener(e, seen));
        setTimeout(() => navigator.sendBeacon && navigator.sendBeacon('<?= $B ?>seen'), 800);
    };
    ['pointermove', 'scroll', 'touchstart', 'keydown'].forEach((e) => addEventListener(e, seen, { passive: true }));
})();
</script>
</body>
</html>
