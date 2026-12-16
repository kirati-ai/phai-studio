//! public/board.php, written as Rust by phs convert (Phai Studio's docs/phs_blueprint.md พ4 ก4): change the PHP and
//! convert again, or take it as yours.
#![allow(non_snake_case, non_upper_case_globals, unused_mut, unused_variables, unused_assignments, unused_labels, unused_parens, unused_braces, unreachable_code, unused_imports, unused_comparisons, clippy::all)]
use phs::php::prelude::*;
use phs::php::rt::{AttrInfo, ClassInfo, MethodInfo, ParamInfo, ABSTRACT, PRIVATE, PROTECTED, STATIC};
#[allow(unused_imports)]
use super::*;

/// `board_groups()` (public/board.php:15)
pub fn fn_board_groups(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut th: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut admin: Value = NULL;
    let mut aen: Value = NULL;
    let mut ath: Value = NULL;
    let mut g: Value = NULL;
    let mut icon: Value = NULL;
    let mut key: Value = NULL;
    let mut nen: Value = NULL;
    let mut nth: Value = NULL;
    let mut out: Value = NULL;
    g = arr([(None, arr([(None, v("news")), (None, v("ti-speakerphone")), (None, v("ประกาศและข่าว")), (None, v("News")), (None, v("รุ่นใหม่และความสามารถใหม่ของ Phai Studio")), (None, v("New releases and what they bring")), (None, v(true))])), (None, arr([(None, v("start")), (None, v("ti-plant")), (None, v("มือใหม่เริ่มต้น")), (None, v("Getting started")), (None, v("ติดตั้ง สร้างโปรเจกต์แรก ถามได้ทุกเรื่อง")), (None, v("Installing, the first project - ask anything")), (None, v(false))])), (None, arr([(None, v("design")), (None, v("ti-layout")), (None, v("ออกแบบหน้าจอ")), (None, v("Designing forms")), (None, v("ฟอร์ม control การจัดวาง และธีม CSS")), (None, v("Forms, controls, layout and CSS themes")), (None, v(false))])), (None, arr([(None, v("rust")), (None, v("ti-code")), (None, v("เขียนโค้ด Rust")), (None, v("Rust code")), (None, v("ภาษา Rust, error จากคอมไพเลอร์, event")), (None, v("The Rust language, compiler errors, events")), (None, v(false))])), (None, arr([(None, v("data")), (None, v("ti-database")), (None, v("ฐานข้อมูลและรายงาน")), (None, v("Data and reports")), (None, v("SQLite, MySQL, PostgreSQL, ตาราง, พิมพ์และ PDF")), (None, v("SQLite, MySQL, PostgreSQL, grids, printing and PDF")), (None, v(false))])), (None, arr([(None, v("mobile")), (None, v("ti-device-mobile")), (None, v("แอปมือถือและเว็บ")), (None, v("Phone apps and web")), (None, v("แอปมือถือ (PWA) และ phai-web")), (None, v("Phone apps (PWA) and phai-web")), (None, v(false))])), (None, arr([(None, v("tips")), (None, v("ti-bulb")), (None, v("เคล็ดลับและบทเรียน")), (None, v("Tips and lessons")), (None, v("แบ่งปันวิธีทำและตัวอย่างโค้ด")), (None, v("Ways of doing things and code to share")), (None, v(false))])), (None, arr([(None, v("show")), (None, v("ti-photo")), (None, v("อวดผลงาน")), (None, v("Show your program")), (None, v("โปรแกรมที่ทำด้วย Phai Studio")), (None, v("Programs made with Phai Studio")), (None, v(false))])), (None, arr([(None, v("bugs")), (None, v("ti-bug")), (None, v("แจ้งปัญหา")), (None, v("Problems")), (None, v("เจอปัญหา บอกวิธีทำให้เกิดซ้ำ")), (None, v("Something wrong - how to make it happen")), (None, v(false))])), (None, arr([(None, v("ideas")), (None, v("ti-sparkles")), (None, v("เสนอความสามารถ")), (None, v("Ideas")), (None, v("อยากให้ Phai Studio ทำอะไรเพิ่ม")), (None, v("What Phai Studio should do next")), (None, v(false))])), (None, arr([(None, v("chat")), (None, v("ti-coffee")), (None, v("พูดคุยทั่วไป")), (None, v("General talk")), (None, v("เรื่องอื่น ๆ")), (None, v("Anything else")), (None, v(false))]))]);
    out = arr([]);
    '__l1: for (__k2, __v3) in rt::each(&g.clone())? {
    let __d4 = __v3;
    key = rt::idx(&__d4, &Value::Int(0))?;
    icon = rt::idx(&__d4, &Value::Int(1))?;
    nth = rt::idx(&__d4, &Value::Int(2))?;
    nen = rt::idx(&__d4, &Value::Int(3))?;
    ath = rt::idx(&__d4, &Value::Int(4))?;
    aen = rt::idx(&__d4, &Value::Int(5))?;
    admin = rt::idx(&__d4, &Value::Int(6))?;
    let __k5 = key.clone(); { let __w6 = arr([(Some(v("key")), key.clone()), (Some(v("icon")), icon.clone()), (Some(v("name")), (if (th.clone()).truthy() { nth.clone() } else { nen.clone() })), (Some(v("about")), (if (th.clone()).truthy() { ath.clone() } else { aen.clone() })), (Some(v("admin")), admin.clone())]); rt::set_path(&mut out, &[K::Key(__k5.clone())], __w6)?; }
    }
    return Ok(out.clone());
    Ok(NULL)
}

/// `board_question()` (public/board.php:39)
pub fn fn_board_question(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut th: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut t: Value = match a_.get(1) { Some(x) => x.clone(), None => NULL };
    let mut a: Value = NULL;
    let mut b: Value = NULL;
    let mut words: Value = NULL;
    words = (if (th.clone()).truthy() { arr([(None, v("ศูนย์")), (None, v("หนึ่ง")), (None, v("สอง")), (None, v("สาม")), (None, v("สี่")), (None, v("ห้า")), (None, v("หก")), (None, v("เจ็ด")), (None, v("แปด")), (None, v("เก้า"))]) } else { arr([(None, v("zero")), (None, v("one")), (None, v("two")), (None, v("three")), (None, v("four")), (None, v("five")), (None, v("six")), (None, v("seven")), (None, v("eight")), (None, v("nine"))]) });
    a = hash::random_int(&[Value::Int(1), Value::Int(9)])?;
    b = hash::random_int(&[Value::Int(1), Value::Int(9)])?;
    let _ = { let __k7 = v("cap"); let __v8 = rt::idx(&rt::cell("_SESSION"), &__k7)?; if __v8.is_null() { let __v8 = arr([]); rt::cell_path("_SESSION", &[K::Key(__k7.clone())], __v8.clone())?; __v8 } else { __v8 } };
    let __k9 = v("cap"); let __k10 = t.clone(); rt::cell_path("_SESSION", &[K::Key(__k9.clone()), K::Key(__k10.clone())], (a.clone()).add(&(b.clone())))?;
    if (Value::Bool((f::count(&[rt::idx(&rt::cell("_SESSION"), &v("cap"))?])).gt(&(Value::Int(20))))).truthy() {
    let __k11 = v("cap"); rt::cell_path("_SESSION", &[K::Key(__k11.clone())], f::array_slice(&[rt::idx(&rt::cell("_SESSION"), &v("cap"))?, (Value::Int(20)).neg(), NULL, v(true)]))?;
    }
    return Ok((if (th.clone()).truthy() { f::cat(&[rt::idx(&words.clone(), &a.clone())?, v(" บวก "), rt::idx(&words.clone(), &b.clone())?, v(" เท่ากับเท่าไร?")]) } else { f::cat(&[v("What is "), rt::idx(&words.clone(), &a.clone())?, v(" plus "), rt::idx(&words.clone(), &b.clone())?, v("?")]) }));
    Ok(NULL)
}

/// `board_db()` (public/board.php:53)
pub fn fn_board_db(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut storage: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut db: Value = NULL;
    if (Value::Bool(!(file::is_dir(&[storage.clone()])).truthy())).truthy() {
    let _ = file::mkdir(&[storage.clone(), Value::Int(509), v(true)]);
    }
    db = rt::new("PDO", &mut [((v("sqlite:")).concat(&(storage.clone()))).concat(&(v("/board.sqlite"))), NULL, NULL, arr([(Some(rt::cconst("PDO", "ATTR_ERRMODE")?), rt::cconst("PDO", "ERRMODE_EXCEPTION")?), (Some(rt::cconst("PDO", "ATTR_DEFAULT_FETCH_MODE")?), rt::cconst("PDO", "FETCH_ASSOC")?)])])?;
    let _ = { let __m12 = db.clone(); rt::call(&__m12, "exec", &mut [v("PRAGMA journal_mode = WAL")])? };
    let _ = { let __m13 = db.clone(); rt::call(&__m13, "exec", &mut [v("PRAGMA foreign_keys = ON")])? };
    let _ = { let __m14 = db.clone(); rt::call(&__m14, "exec", &mut [v("CREATE TABLE IF NOT EXISTS topics (id INTEGER PRIMARY KEY, grp TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL, name TEXT NOT NULL, ip TEXT NOT NULL, at INTEGER NOT NULL, last_at INTEGER NOT NULL, replies INTEGER NOT NULL DEFAULT 0, views INTEGER NOT NULL DEFAULT 0)")])? };
    let _ = { let __m15 = db.clone(); rt::call(&__m15, "exec", &mut [v("CREATE INDEX IF NOT EXISTS topics_grp ON topics (grp, last_at)")])? };
    let _ = { let __m16 = db.clone(); rt::call(&__m16, "exec", &mut [v("CREATE TABLE IF NOT EXISTS replies (id INTEGER PRIMARY KEY, topic INTEGER NOT NULL REFERENCES topics(id) ON DELETE CASCADE, body TEXT NOT NULL, name TEXT NOT NULL, ip TEXT NOT NULL, at INTEGER NOT NULL)")])? };
    let _ = { let __m17 = db.clone(); rt::call(&__m17, "exec", &mut [v("CREATE INDEX IF NOT EXISTS replies_topic ON replies (topic, id)")])? };
    let _ = { let __m18 = db.clone(); rt::call(&__m18, "exec", &mut [v("CREATE TABLE IF NOT EXISTS posts (ip TEXT NOT NULL, at INTEGER NOT NULL)")])? };
    return Ok(db.clone());
    Ok(NULL)
}

/// `board_text()` (public/board.php:70)
pub fn fn_board_text(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut s: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut html: Value = NULL;
    let mut i: Value = NULL;
    let mut p: Value = NULL;
    let mut parts: Value = NULL;
    let mut t: Value = NULL;
    parts = f::explode(&[v("```"), s.clone()]);
    html = v("");
    '__l19: for (__k20, __v21) in rt::each(&parts.clone())? {
    i = __k20;
    p = __v21;
    if (Value::Bool(((i.clone()).rem(&(Value::Int(2)))).same(&(Value::Int(1))))).truthy() {
    let _ = { let __v22 = ((v("<pre class=\"code\"><code>")).concat(&(f::htmlspecialchars(&[f::trim(&[p.clone(), v("\r\n")]), v(3i64), v("UTF-8")])))).concat(&(v("</code></pre>"))); html.append(&__v22) };
    continue '__l19;
    }
    t = f::htmlspecialchars(&[p.clone(), v(3i64), v("UTF-8")]);
    t = rt::fcall("preg_replace", &mut [v("~https?://[^\\s<>\"']+~u"), v("<a href=\"$0\" rel=\"nofollow ugc noopener\" target=\"_blank\">$0</a>"), t.clone()])?;
    let _ = { let __v23 = f::nl2br(&[(if (Value::Bool((f::trim(&[t.clone(), v("\r\n")])).same(&(v(""))))).truthy() { v("") } else { t.clone() })]); html.append(&__v23) };
    }
    return Ok(html.clone());
    Ok(NULL)
}

/// `board_ago()` (public/board.php:86)
pub fn fn_board_ago(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut at: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut th: Value = match a_.get(1) { Some(x) => x.clone(), None => NULL };
    let mut d: Value = NULL;
    d = (f::time(&[])).sub(&(at.clone()));
    if (Value::Bool((d.clone()).lt(&(Value::Int(60))))).truthy() {
    return Ok((if (th.clone()).truthy() { v("เมื่อสักครู่") } else { v("just now") }));
    }
    if (Value::Bool((d.clone()).lt(&(Value::Int(3600))))).truthy() {
    return Ok((if (th.clone()).truthy() { (text::intdiv(&[d.clone(), Value::Int(60)])?).concat(&(v(" นาทีที่แล้ว"))) } else { (text::intdiv(&[d.clone(), Value::Int(60)])?).concat(&(v(" min ago"))) }));
    }
    if (Value::Bool((d.clone()).lt(&(Value::Int(86400))))).truthy() {
    return Ok((if (th.clone()).truthy() { (text::intdiv(&[d.clone(), Value::Int(3600)])?).concat(&(v(" ชั่วโมงที่แล้ว"))) } else { (text::intdiv(&[d.clone(), Value::Int(3600)])?).concat(&(v(" h ago"))) }));
    }
    if (Value::Bool((d.clone()).lt(&((Value::Int(86400)).mul(&(Value::Int(30))))))).truthy() {
    return Ok((if (th.clone()).truthy() { (text::intdiv(&[d.clone(), Value::Int(86400)])?).concat(&(v(" วันที่แล้ว"))) } else { (text::intdiv(&[d.clone(), Value::Int(86400)])?).concat(&(v(" days ago"))) }));
    }
    return Ok(f::date(&[(if (th.clone()).truthy() { v("d/m/Y") } else { v("d M Y") }), at.clone()]));
    Ok(NULL)
}

/// `board_monrak()` (public/board.php:97)
pub fn fn_board_monrak(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut d: Value = NULL;
    '__l24: for (__k25, __v26) in rt::each(&arr([(None, { let __t27 = proc::getenv(&[v("MONRAK_SITE")]); if __t27.truthy() { __t27 } else { v("") } }), (None, v("/www/wwwroot/monrak.net")), (None, (rt::site_path("public")).concat(&(v("/../monrak-site")))), (None, v("D:/DesktopServer/www/monrak-site"))]))? {
    d = __v26;
    if (Value::Bool((Value::Bool(!(d.clone()).same(&(v(""))))).truthy() && (file::is_file(&[(d.clone()).concat(&(v("/src/Site.php")))])).truthy())).truthy() {
    return Ok((d.clone()).concat(&(v("/src/Site.php"))));
    }
    }
    return Ok(NULL);
    Ok(NULL)
}

/// `board_page()` (public/board.php:108)
pub fn fn_board_page(ctx: &Ctx, a_: &mut [Value]) -> R {
    let mut path: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut B: Value = match a_.get(1) { Some(x) => x.clone(), None => NULL };
    let mut th: Value = match a_.get(2) { Some(x) => x.clone(), None => NULL };
    let mut storage: Value = match a_.get(3) { Some(x) => x.clone(), None => NULL };
    let mut error: Value = rt::bx(NULL);
    let mut L: Value = NULL;
    let mut admin: Value = NULL;
    let mut body: Value = NULL;
    let mut c: Value = NULL;
    let mut check: Value = NULL;
    let mut counts: Value = NULL;
    let mut csrf: Value = NULL;
    let mut db: Value = NULL;
    let mut del: Value = NULL;
    let mut dialog: Value = NULL;
    let mut e: Value = NULL;
    let mut exists: Value = NULL;
    let mut form: Value = NULL;
    let mut g: Value = NULL;
    let mut go: Value = NULL;
    let mut groups: Value = NULL;
    let mut grp: Value = NULL;
    let mut id: Value = NULL;
    let mut ip: Value = NULL;
    let mut latest: Value = NULL;
    let mut list: Value = NULL;
    let mut m: Value = NULL;
    let mut method: Value = NULL;
    let mut n: Value = NULL;
    let mut name: Value = NULL;
    let mut now: Value = NULL;
    let mut opener: Value = NULL;
    let mut other: Value = NULL;
    let mut page: Value = NULL;
    let mut posted: Value = NULL;
    let mut q: Value = NULL;
    let mut r: Value = NULL;
    let mut remember: Value = NULL;
    let mut reply: Value = NULL;
    let mut rid: Value = NULL;
    let mut row: Value = NULL;
    let mut savedName: Value = NULL;
    let mut site: Value = NULL;
    let mut sub: Value = NULL;
    let mut t: Value = NULL;
    let mut title: Value = NULL;
    let mut topic: Value = NULL;
    let mut __extra: Array = Array::new();
    if (Value::Bool((Value::Bool(!(path.clone()).same(&(v("/board"))))).truthy() && (Value::Bool(!(f::str_starts_with(&[path.clone(), v("/board/")])).truthy())).truthy())).truthy() {
    return Ok(NULL);
    }
    if (Value::Bool(!(sapi::session_status(&[])).same(&(rt::gconst("PHP_SESSION_ACTIVE")?)))).truthy() {
    let _ = sapi::session_name(&[v("phaiboard")]);
    let _ = sapi::session_set_cookie_params(&[arr([(Some(v("path")), B.clone()), (Some(v("httponly")), v(true)), (Some(v("samesite")), v("Lax")), (Some(v("secure")), Value::Bool(!(Value::Bool(!(rt::idx(&rt::cell("_SERVER"), &v("HTTPS"))?).truthy())).truthy()))])]);
    let _ = sapi::session_start(&[]);
    }
    let _ = { let __k28 = v("csrf"); let __v29 = rt::idx(&rt::cell("_SESSION"), &__k28)?; if __v29.is_null() { let __v29 = text::bin2hex(&[hash::random_bytes(&[Value::Int(16)])?]); rt::cell_path("_SESSION", &[K::Key(__k28.clone())], __v29.clone())?; __v29 } else { __v29 } };
    csrf = rt::idx(&rt::cell("_SESSION"), &v("csrf"))?;
    e = { let __ctx30 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx30;     let mut s: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
Ok(f::htmlspecialchars(&[s.clone(), v(3i64), v("UTF-8")])) }) };
    groups = fn_board_groups(&Ctx::NONE, &mut [th.clone()])?;
    let mut __e32: Option<Throw> = None;
    '__t31: {
    db = match fn_board_db(&Ctx::NONE, &mut [storage.clone()]) { Ok(v) => v, Err(e) => { __e32 = Some(e); break '__t31; } };
    }
    if let Some(__x33) = __e32.take() {
    if rt::instance_of(&__x33.0, "Throwable") {
    let _ = sapi::http_response_code(&[Value::Int(503)]);
    rt::echo(&(if (th.clone()).truthy() { v("ชุมชนคนรัก Rust ยังใช้ไม่ได้ในตอนนี้ ลองใหม่ภายหลัง") } else { v("The Rust Lovers Community is not available right now - try again later.") }));
    let _ = rt::exit(&NULL)?;
    } else { return Err(__x33); }
    }
    ip = f::substr(&[({ let __t35 = rt::idx(&rt::cell("_SERVER"), &v("REMOTE_ADDR"))?; if __t35.is_null() { v("") } else { __t35 } }).strval(), Value::Int(0), Value::Int(45)]);
    admin = { let __t36 = rt::idx(&rt::cell("_SESSION"), &v("board_admin"))?; if __t36.is_null() { NULL } else { __t36 } };
    go = { let __ctx37 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx37;     let mut to: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };

    let _ = sapi::header(&[(v("Location: ")).concat(&(to.clone())), v(true), Value::Int(303)]);
    let _ = rt::exit(&NULL)?;
    Ok(NULL) }) };
    L = (if (th.clone()).truthy() { arr([(Some(v("title")), v("ชุมชนคนรัก Rust")), (Some(v("lead")), v("ถาม ตอบ และแบ่งปันความรู้เรื่อง Rust และ Phai Studio ใครก็เขียนได้ ไม่ต้องสมัคร")), (Some(v("close")), v("ปิด")), (Some(v("topics")), v("กระทู้")), (Some(v("replies")), v("ตอบ")), (Some(v("views")), v("อ่าน")), (Some(v("latest")), v("กระทู้ล่าสุด")), (Some(v("new")), v("ตั้งกระทู้ใหม่")), (Some(v("none")), v("ยังไม่มีกระทู้ในหมวดนี้ เริ่มเป็นคนแรกได้เลย")), (Some(v("name")), v("ชื่อ (ไม่ใส่ก็ได้)")), (Some(v("subject")), v("หัวข้อ")), (Some(v("body")), v("รายละเอียด")), (Some(v("reply")), v("ตอบกระทู้")), (Some(v("send")), v("ส่ง")), (Some(v("post")), v("ตั้งกระทู้")), (Some(v("group")), v("หมวด")), (Some(v("anon")), v("ไม่ระบุชื่อ")), (Some(v("code")), v("ใส่โค้ดระหว่าง ``` สองชุด จะขึ้นเป็นกรอบโค้ด")), (Some(v("back")), v("กลับไปหน้ารวม")), (Some(v("home")), v("หน้าหลัก")), (Some(v("all")), v("ทุกหมวด")), (Some(v("tooMany")), v("ส่งบ่อยเกินไป รอสักครู่แล้วลองใหม่")), (Some(v("tooFast")), v("ส่งเร็วเกินไป ลองอีกครั้ง")), (Some(v("empty")), v("ใส่หัวข้อและรายละเอียดก่อนส่ง")), (Some(v("links")), v("ใส่ลิงก์ได้ไม่เกิน 3 ลิงก์")), (Some(v("stale")), v("หน้านี้เปิดไว้นานเกินไป ลองส่งอีกครั้ง")), (Some(v("notFound")), v("ไม่พบกระทู้นี้ อาจถูกลบไปแล้ว")), (Some(v("admin")), v("หลังบ้าน")), (Some(v("login")), v("เข้าสู่ระบบ")), (Some(v("user")), v("ผู้ใช้")), (Some(v("pass")), v("รหัสผ่าน")), (Some(v("logout")), v("ออกจากระบบ")), (Some(v("delete")), v("ลบ")), (Some(v("sure")), v("ลบจริงไหม?")), (Some(v("wrong")), v("ผู้ใช้หรือรหัสผ่านไม่ถูก")), (Some(v("locked")), v("ลองผิดหลายครั้ง รอ 15 นาที")), (Some(v("noAdmin")), v("ยังเข้าหลังบ้านไม่ได้: ไม่พบระบบผู้ใช้ของ monrak.net")), (Some(v("recentReplies")), v("คำตอบล่าสุด")), (Some(v("onlyAdmin")), v("หมวดนี้ตั้งกระทู้ได้เฉพาะผู้ดูแล")), (Some(v("page")), v("หน้า")), (Some(v("by")), v("โดย")), (Some(v("rules")), v("เขียนอย่างสุภาพ ข้อความที่ไม่เหมาะสมจะถูกลบ")), (Some(v("cap")), v("คำถามกันสแปม")), (Some(v("capHint")), v("ตอบเป็นตัวเลข")), (Some(v("capWrong")), v("คำตอบคำถามกันสแปมไม่ถูก ลองข้อใหม่"))]) } else { arr([(Some(v("title")), v("Rust Lovers Community")), (Some(v("lead")), v("Ask, answer and share what you know about Rust and Phai Studio - anyone may write, no sign-up.")), (Some(v("close")), v("Close")), (Some(v("topics")), v("topics")), (Some(v("replies")), v("replies")), (Some(v("views")), v("views")), (Some(v("latest")), v("Latest topics")), (Some(v("new")), v("New topic")), (Some(v("none")), v("No topic here yet - start the first.")), (Some(v("name")), v("Name (optional)")), (Some(v("subject")), v("Subject")), (Some(v("body")), v("Details")), (Some(v("reply")), v("Reply")), (Some(v("send")), v("Send")), (Some(v("post")), v("Post topic")), (Some(v("group")), v("Group")), (Some(v("anon")), v("Anonymous")), (Some(v("code")), v("Put code between two ``` lines to show it as code")), (Some(v("back")), v("All groups")), (Some(v("home")), v("Home")), (Some(v("all")), v("All groups")), (Some(v("tooMany")), v("Too many posts - wait a little and try again")), (Some(v("tooFast")), v("Sent too quickly - try again")), (Some(v("empty")), v("Give a subject and some details first")), (Some(v("links")), v("At most 3 links in a post")), (Some(v("stale")), v("This page was open too long - send it again")), (Some(v("notFound")), v("No such topic - it may have been deleted")), (Some(v("admin")), v("Back office")), (Some(v("login")), v("Sign in")), (Some(v("user")), v("User")), (Some(v("pass")), v("Password")), (Some(v("logout")), v("Sign out")), (Some(v("delete")), v("Delete")), (Some(v("sure")), v("Delete it?")), (Some(v("wrong")), v("Wrong user or password")), (Some(v("locked")), v("Too many tries - wait 15 minutes")), (Some(v("noAdmin")), v("The back office cannot open: monrak.net's users were not found")), (Some(v("recentReplies")), v("Latest replies")), (Some(v("onlyAdmin")), v("Only the back office starts topics here")), (Some(v("page")), v("Page")), (Some(v("by")), v("by")), (Some(v("rules")), v("Be kind - what is not fit will be deleted")), (Some(v("cap")), v("Anti-spam question")), (Some(v("capHint")), v("answer with a number")), (Some(v("capWrong")), v("The anti-spam answer was wrong - try the new one"))]) });
    sub = f::substr(&[path.clone(), f::strlen(&[v("/board")])]);
    rt::cell_set(&error, v(""));
    method = { let __t38 = rt::idx(&rt::cell("_SERVER"), &v("REQUEST_METHOD"))?; if __t38.is_null() { v("GET") } else { __t38 } };
    posted = Value::Bool((Value::Bool((method.clone()).same(&(v("POST"))))).truthy() && (hash::hash_equals(&[csrf.clone(), ({ let __t39 = rt::idx(&rt::cell("_POST"), &v("csrf"))?; if __t39.is_null() { v("") } else { __t39 } }).strval()])?).truthy());
    check = { let db = db.clone(); let ip = ip.clone(); let L = L.clone(); let admin = admin.clone(); let __ctx40 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx40;     let mut body: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut title: Value = match a_.get(1) { Some(x) => x.clone(), None => v("x") };
let mut db = db.clone(); let mut ip = ip.clone(); let mut L = L.clone(); let mut admin = admin.clone(); let mut at: Value = NULL; let mut got: Value = NULL; let mut q: Value = NULL; let mut shown: Value = NULL; let mut want: Value = NULL; 
    if (Value::Bool((Value::Bool(!({ let __t41 = rt::idx(&rt::cell("_POST"), &v("website"))?; if __t41.is_null() { v("") } else { __t41 } }).same(&(v(""))))).truthy() || (super::public_index::fn_is_bot(&Ctx::NONE, &mut [])?).truthy())).truthy() {
    return Ok(rt::idx(&L.clone(), &v("tooFast"))?);
    }
    shown = Value::Int(({ let __t42 = rt::idx(&rt::cell("_POST"), &v("t"))?; if __t42.is_null() { Value::Int(0) } else { __t42 } }).int());
    at = text::intdiv(&[shown.clone(), Value::Int(100)])?;
    if (Value::Bool((Value::Bool((shown.clone()).le(&(Value::Int(0))))).truthy() || (Value::Bool(((f::time(&[])).sub(&(at.clone()))).lt(&(Value::Int(3))))).truthy())).truthy() {
    return Ok(rt::idx(&L.clone(), &v("tooFast"))?);
    }
    if (Value::Bool(((f::time(&[])).sub(&(at.clone()))).gt(&(Value::Int(86400))))).truthy() {
    return Ok(rt::idx(&L.clone(), &v("stale"))?);
    }
    if (Value::Bool((Value::Bool((f::trim(&[body.clone()])).same(&(v(""))))).truthy() || (Value::Bool((f::trim(&[title.clone()])).same(&(v(""))))).truthy())).truthy() {
    return Ok(rt::idx(&L.clone(), &v("empty"))?);
    }
    if (Value::Bool((rt::fcall("preg_match_all", &mut [v("~https?://~i"), body.clone()])?).gt(&(Value::Int(3))))).truthy() {
    return Ok(rt::idx(&L.clone(), &v("links"))?);
    }
    if (Value::Bool(!(admin.clone()).truthy())).truthy() {
    want = { let __t43 = rt::idx(&rt::idx(&rt::cell("_SESSION"), &v("cap"))?, &shown.clone())?; if __t43.is_null() { NULL } else { __t43 } };
    got = f::trim(&[text::strtr(&[({ let __t44 = rt::idx(&rt::cell("_POST"), &v("cap"))?; if __t44.is_null() { v("") } else { __t44 } }).strval(), arr([(Some(v("๐")), v("0")), (Some(v("๑")), v("1")), (Some(v("๒")), v("2")), (Some(v("๓")), v("3")), (Some(v("๔")), v("4")), (Some(v("๕")), v("5")), (Some(v("๖")), v("6")), (Some(v("๗")), v("7")), (Some(v("๘")), v("8")), (Some(v("๙")), v("9"))])])]);
    rt::cell_unset("_SESSION", &[v("cap"), shown.clone()]);
    if (Value::Bool((Value::Bool((want.clone()).same(&(NULL)))).truthy() || (Value::Bool(!(got.clone()).same(&((want.clone()).strval())))).truthy())).truthy() {
    return Ok(rt::idx(&L.clone(), &v("capWrong"))?);
    }
    }
    if (Value::Bool(!(admin.clone()).truthy())).truthy() {
    q = { let __m45 = db.clone(); rt::call(&__m45, "prepare", &mut [v("SELECT COUNT(*) FROM posts WHERE ip = ? AND at > ?")])? };
    let _ = { let __m46 = q.clone(); rt::call(&__m46, "execute", &mut [arr([(None, ip.clone()), (None, (f::time(&[])).sub(&(Value::Int(600))))])])? };
    if (Value::Bool((Value::Int(({ let __m47 = q.clone(); rt::call(&__m47, "fetchColumn", &mut [])? }).int())).ge(&(Value::Int(5))))).truthy() {
    return Ok(rt::idx(&L.clone(), &v("tooMany"))?);
    }
    }
    return Ok(v(""));
    Ok(NULL) }) };
    name = { let L = L.clone(); let _POST = rt::cell("_POST"); let __ctx48 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx48; let mut L = L.clone(); let mut _POST = _POST.clone(); Ok({ let __t50 = f::mb_substr(&[f::trim(&[({ let __t49 = rt::idx(&rt::cell("_POST"), &v("name"))?; if __t49.is_null() { v("") } else { __t49 } }).strval()]), Value::Int(0), Value::Int(40)]); if __t50.truthy() { __t50 } else { rt::idx(&L.clone(), &v("anon"))? } }) }) };
    remember = { let B = B.clone(); let L = L.clone(); let __ctx51 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx51;     let mut n: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
let mut B = B.clone(); let mut L = L.clone(); 
    if (Value::Bool(!(n.clone()).same(&(rt::idx(&L.clone(), &v("anon"))?)))).truthy() {
    let _ = sapi::setcookie(&[v("board_name"), n.clone(), arr([(Some(v("expires")), (f::time(&[])).add(&((Value::Int(86400)).mul(&(Value::Int(365)))))), (Some(v("path")), B.clone()), (Some(v("samesite")), v("Lax"))])]);
    }
    Ok(NULL) }) };
    if (Value::Bool((Value::Bool((sub.clone()).same(&(v("/admin"))))).truthy() || (f::str_starts_with(&[sub.clone(), v("/admin/")])).truthy())).truthy() {
    if (Value::Bool((posted.clone()).truthy() && (Value::Bool(({ let __t52 = rt::idx(&rt::cell("_POST"), &v("do"))?; if __t52.is_null() { v("") } else { __t52 } }).same(&(v("login"))))).truthy())).truthy() {
    site = fn_board_monrak(&Ctx::NONE, &mut [])?;
    if (Value::Bool(!(site.clone()).truthy())).truthy() {
    rt::cell_set(&error, rt::idx(&L.clone(), &v("noAdmin"))?);
    } else {
    let _ = { let mut __s = __extra.clone(); __s.set(Key::of_str("B"), B.clone()); __s.set(Key::of_str("L"), L.clone()); __s.set(Key::of_str("admin"), admin.clone()); __s.set(Key::of_str("body"), body.clone()); __s.set(Key::of_str("c"), c.clone()); __s.set(Key::of_str("check"), check.clone()); __s.set(Key::of_str("counts"), counts.clone()); __s.set(Key::of_str("csrf"), csrf.clone()); __s.set(Key::of_str("db"), db.clone()); __s.set(Key::of_str("del"), del.clone()); __s.set(Key::of_str("dialog"), dialog.clone()); __s.set(Key::of_str("e"), e.clone()); __s.set(Key::of_str("exists"), exists.clone()); __s.set(Key::of_str("form"), form.clone()); __s.set(Key::of_str("g"), g.clone()); __s.set(Key::of_str("go"), go.clone()); __s.set(Key::of_str("groups"), groups.clone()); __s.set(Key::of_str("grp"), grp.clone()); __s.set(Key::of_str("id"), id.clone()); __s.set(Key::of_str("ip"), ip.clone()); __s.set(Key::of_str("latest"), latest.clone()); __s.set(Key::of_str("list"), list.clone()); __s.set(Key::of_str("m"), m.clone()); __s.set(Key::of_str("method"), method.clone()); __s.set(Key::of_str("n"), n.clone()); __s.set(Key::of_str("name"), name.clone()); __s.set(Key::of_str("now"), now.clone()); __s.set(Key::of_str("opener"), opener.clone()); __s.set(Key::of_str("other"), other.clone()); __s.set(Key::of_str("page"), page.clone()); __s.set(Key::of_str("path"), path.clone()); __s.set(Key::of_str("posted"), posted.clone()); __s.set(Key::of_str("q"), q.clone()); __s.set(Key::of_str("r"), r.clone()); __s.set(Key::of_str("remember"), remember.clone()); __s.set(Key::of_str("reply"), reply.clone()); __s.set(Key::of_str("rid"), rid.clone()); __s.set(Key::of_str("row"), row.clone()); __s.set(Key::of_str("savedName"), savedName.clone()); __s.set(Key::of_str("site"), site.clone()); __s.set(Key::of_str("storage"), storage.clone()); __s.set(Key::of_str("sub"), sub.clone()); __s.set(Key::of_str("t"), t.clone()); __s.set(Key::of_str("th"), th.clone()); __s.set(Key::of_str("title"), title.clone()); __s.set(Key::of_str("topic"), topic.clone()); let __r = phs::php::include::include("require_once", &site.clone(), &mut __s)?; if let Some(x) = __s.get(&Key::of_str("B")) { B = x.clone(); } if let Some(x) = __s.get(&Key::of_str("L")) { L = x.clone(); } if let Some(x) = __s.get(&Key::of_str("admin")) { admin = x.clone(); } if let Some(x) = __s.get(&Key::of_str("body")) { body = x.clone(); } if let Some(x) = __s.get(&Key::of_str("c")) { c = x.clone(); } if let Some(x) = __s.get(&Key::of_str("check")) { check = x.clone(); } if let Some(x) = __s.get(&Key::of_str("counts")) { counts = x.clone(); } if let Some(x) = __s.get(&Key::of_str("csrf")) { csrf = x.clone(); } if let Some(x) = __s.get(&Key::of_str("db")) { db = x.clone(); } if let Some(x) = __s.get(&Key::of_str("del")) { del = x.clone(); } if let Some(x) = __s.get(&Key::of_str("dialog")) { dialog = x.clone(); } if let Some(x) = __s.get(&Key::of_str("e")) { e = x.clone(); } if let Some(x) = __s.get(&Key::of_str("exists")) { exists = x.clone(); } if let Some(x) = __s.get(&Key::of_str("form")) { form = x.clone(); } if let Some(x) = __s.get(&Key::of_str("g")) { g = x.clone(); } if let Some(x) = __s.get(&Key::of_str("go")) { go = x.clone(); } if let Some(x) = __s.get(&Key::of_str("groups")) { groups = x.clone(); } if let Some(x) = __s.get(&Key::of_str("grp")) { grp = x.clone(); } if let Some(x) = __s.get(&Key::of_str("id")) { id = x.clone(); } if let Some(x) = __s.get(&Key::of_str("ip")) { ip = x.clone(); } if let Some(x) = __s.get(&Key::of_str("latest")) { latest = x.clone(); } if let Some(x) = __s.get(&Key::of_str("list")) { list = x.clone(); } if let Some(x) = __s.get(&Key::of_str("m")) { m = x.clone(); } if let Some(x) = __s.get(&Key::of_str("method")) { method = x.clone(); } if let Some(x) = __s.get(&Key::of_str("n")) { n = x.clone(); } if let Some(x) = __s.get(&Key::of_str("name")) { name = x.clone(); } if let Some(x) = __s.get(&Key::of_str("now")) { now = x.clone(); } if let Some(x) = __s.get(&Key::of_str("opener")) { opener = x.clone(); } if let Some(x) = __s.get(&Key::of_str("other")) { other = x.clone(); } if let Some(x) = __s.get(&Key::of_str("page")) { page = x.clone(); } if let Some(x) = __s.get(&Key::of_str("path")) { path = x.clone(); } if let Some(x) = __s.get(&Key::of_str("posted")) { posted = x.clone(); } if let Some(x) = __s.get(&Key::of_str("q")) { q = x.clone(); } if let Some(x) = __s.get(&Key::of_str("r")) { r = x.clone(); } if let Some(x) = __s.get(&Key::of_str("remember")) { remember = x.clone(); } if let Some(x) = __s.get(&Key::of_str("reply")) { reply = x.clone(); } if let Some(x) = __s.get(&Key::of_str("rid")) { rid = x.clone(); } if let Some(x) = __s.get(&Key::of_str("row")) { row = x.clone(); } if let Some(x) = __s.get(&Key::of_str("savedName")) { savedName = x.clone(); } if let Some(x) = __s.get(&Key::of_str("site")) { site = x.clone(); } if let Some(x) = __s.get(&Key::of_str("storage")) { storage = x.clone(); } if let Some(x) = __s.get(&Key::of_str("sub")) { sub = x.clone(); } if let Some(x) = __s.get(&Key::of_str("t")) { t = x.clone(); } if let Some(x) = __s.get(&Key::of_str("th")) { th = x.clone(); } if let Some(x) = __s.get(&Key::of_str("title")) { title = x.clone(); } if let Some(x) = __s.get(&Key::of_str("topic")) { topic = x.clone(); } __r };
    r = rt::scall(ctx, "Site", "login", &mut [f::trim(&[({ let __t53 = rt::idx(&rt::cell("_POST"), &v("user"))?; if __t53.is_null() { v("") } else { __t53 } }).strval()]), ({ let __t54 = rt::idx(&rt::cell("_POST"), &v("pass"))?; if __t54.is_null() { v("") } else { __t54 } }).strval()])?;
    if (Value::Bool((r.clone()).truthy() && (Value::Bool(!(rt::idx(&r.clone(), &v("locked"))?).truthy())).truthy())).truthy() {
    let _ = sapi::session_regenerate_id(&[v(true)]);
    let __k55 = v("board_admin"); rt::cell_path("_SESSION", &[K::Key(__k55.clone())], rt::idx(&r.clone(), &v("username"))?)?;
    let _ = { let __f56 = go.clone(); rt::invoke(&__f56, &mut [(B.clone()).concat(&(v("board/admin")))])? };
    }
    rt::cell_set(&error, (if (r.clone()).truthy() { rt::idx(&L.clone(), &v("locked"))? } else { rt::idx(&L.clone(), &v("wrong"))? }));
    }
    } else if (Value::Bool((Value::Bool((posted.clone()).truthy() && (admin.clone()).truthy())).truthy() && (Value::Bool(({ let __t57 = rt::idx(&rt::cell("_POST"), &v("do"))?; if __t57.is_null() { v("") } else { __t57 } }).same(&(v("logout"))))).truthy())).truthy() {
    rt::cell_unset("_SESSION", &[v("board_admin")]);
    let _ = { let __f58 = go.clone(); rt::invoke(&__f58, &mut [(B.clone()).concat(&(v("board")))])? };
    } else if (Value::Bool((Value::Bool((posted.clone()).truthy() && (admin.clone()).truthy())).truthy() && (Value::Bool(({ let __t59 = rt::idx(&rt::cell("_POST"), &v("do"))?; if __t59.is_null() { v("") } else { __t59 } }).same(&(v("delete"))))).truthy())).truthy() {
    id = Value::Int(({ let __t60 = rt::idx(&rt::cell("_POST"), &v("id"))?; if __t60.is_null() { Value::Int(0) } else { __t60 } }).int());
    if (Value::Bool(({ let __t61 = rt::idx(&rt::cell("_POST"), &v("kind"))?; if __t61.is_null() { v("") } else { __t61 } }).same(&(v("topic"))))).truthy() {
    let _ = { let __m63 = { let __m62 = db.clone(); rt::call(&__m62, "prepare", &mut [v("DELETE FROM topics WHERE id = ?")])? }; rt::call(&__m63, "execute", &mut [arr([(None, id.clone())])])? };
    } else {
    t = { let __m64 = db.clone(); rt::call(&__m64, "prepare", &mut [v("SELECT topic FROM replies WHERE id = ?")])? };
    let _ = { let __m65 = t.clone(); rt::call(&__m65, "execute", &mut [arr([(None, id.clone())])])? };
    topic = Value::Int(({ let __m66 = t.clone(); rt::call(&__m66, "fetchColumn", &mut [])? }).int());
    let _ = { let __m68 = { let __m67 = db.clone(); rt::call(&__m67, "prepare", &mut [v("DELETE FROM replies WHERE id = ?")])? }; rt::call(&__m68, "execute", &mut [arr([(None, id.clone())])])? };
    let _ = { let __m70 = { let __m69 = db.clone(); rt::call(&__m69, "prepare", &mut [v("UPDATE topics SET replies = (SELECT COUNT(*) FROM replies WHERE topic = ?) WHERE id = ?")])? }; rt::call(&__m70, "execute", &mut [arr([(None, topic.clone()), (None, topic.clone())])])? };
    }
    let _ = { let __f71 = go.clone(); rt::invoke(&__f71, &mut [({ let __t72 = rt::idx(&rt::cell("_POST"), &v("back"))?; if __t72.is_null() { (B.clone()).concat(&(v("board/admin"))) } else { __t72 } }).strval()])? };
    }
    }
    if (Value::Bool((posted.clone()).truthy() && (Value::Bool((sub.clone()).same(&(v("/new"))))).truthy())).truthy() {
    grp = ({ let __t73 = rt::idx(&rt::cell("_POST"), &v("grp"))?; if __t73.is_null() { v("") } else { __t73 } }).strval();
    title = f::mb_substr(&[f::trim(&[({ let __t74 = rt::idx(&rt::cell("_POST"), &v("title"))?; if __t74.is_null() { v("") } else { __t74 } }).strval()]), Value::Int(0), Value::Int(120)]);
    body = f::mb_substr(&[f::trim(&[({ let __t75 = rt::idx(&rt::cell("_POST"), &v("body"))?; if __t75.is_null() { v("") } else { __t75 } }).strval()]), Value::Int(0), Value::Int(8000)]);
    rt::cell_set(&error, (if (Value::Bool(!(rt::idx(&groups.clone(), &grp.clone())?).is_null())).truthy() { { let __f76 = check.clone(); rt::invoke(&__f76, &mut [body.clone(), title.clone()])? } } else { rt::idx(&L.clone(), &v("empty"))? }));
    if (Value::Bool((Value::Bool((Value::Bool(!(rt::cell(&error)).truthy())).truthy() && (rt::idx(&rt::idx(&groups.clone(), &grp.clone())?, &v("admin"))?).truthy())).truthy() && (Value::Bool(!(admin.clone()).truthy())).truthy())).truthy() {
    rt::cell_set(&error, rt::idx(&L.clone(), &v("onlyAdmin"))?);
    }
    if (Value::Bool(!(rt::cell(&error)).truthy())).truthy() {
    n = (if (Value::Bool((admin.clone()).truthy() && (Value::Bool((f::trim(&[({ let __t77 = rt::idx(&rt::cell("_POST"), &v("name"))?; if __t77.is_null() { v("") } else { __t77 } }).strval()])).same(&(v(""))))).truthy())).truthy() { v("Phai Studio") } else { { let __f78 = name.clone(); rt::invoke(&__f78, &mut [])? } });
    now = f::time(&[]);
    let _ = { let __m80 = { let __m79 = db.clone(); rt::call(&__m79, "prepare", &mut [v("INSERT INTO topics (grp, title, body, name, ip, at, last_at) VALUES (?, ?, ?, ?, ?, ?, ?)")])? }; rt::call(&__m80, "execute", &mut [arr([(None, grp.clone()), (None, title.clone()), (None, body.clone()), (None, n.clone()), (None, ip.clone()), (None, now.clone()), (None, now.clone())])])? };
    id = Value::Int(({ let __m81 = db.clone(); rt::call(&__m81, "lastInsertId", &mut [])? }).int());
    let _ = { let __m83 = { let __m82 = db.clone(); rt::call(&__m82, "prepare", &mut [v("INSERT INTO posts (ip, at) VALUES (?, ?)")])? }; rt::call(&__m83, "execute", &mut [arr([(None, ip.clone()), (None, now.clone())])])? };
    let _ = { let __f84 = remember.clone(); rt::invoke(&__f84, &mut [n.clone()])? };
    let _ = { let __f85 = go.clone(); rt::invoke(&__f85, &mut [((B.clone()).concat(&(v("board/t/")))).concat(&(id.clone()))])? };
    }
    sub = (v("/c/")).concat(&(grp.clone()));
    }
    if (Value::Bool((posted.clone()).truthy() && ({ let mut __a86: Vec<Value> = vec![v("~^/t/(\\d+)/reply$~"), sub.clone(), m.clone()]; let __r87 = rt::fcall("preg_match", &mut __a86)?; if let Some(__b) = __a86.get(2) { m = __b.clone(); } __r87 }).truthy())).truthy() {
    id = Value::Int((rt::idx(&m.clone(), &Value::Int(1))?).int());
    body = f::mb_substr(&[f::trim(&[({ let __t88 = rt::idx(&rt::cell("_POST"), &v("body"))?; if __t88.is_null() { v("") } else { __t88 } }).strval()]), Value::Int(0), Value::Int(8000)]);
    rt::cell_set(&error, { let __f89 = check.clone(); rt::invoke(&__f89, &mut [body.clone()])? });
    exists = { let __m90 = db.clone(); rt::call(&__m90, "prepare", &mut [v("SELECT COUNT(*) FROM topics WHERE id = ?")])? };
    let _ = { let __m91 = exists.clone(); rt::call(&__m91, "execute", &mut [arr([(None, id.clone())])])? };
    if (Value::Bool((Value::Bool(!(rt::cell(&error)).truthy())).truthy() && (Value::Bool((Value::Int(({ let __m92 = exists.clone(); rt::call(&__m92, "fetchColumn", &mut [])? }).int())).same(&(Value::Int(1))))).truthy())).truthy() {
    n = { let __f93 = name.clone(); rt::invoke(&__f93, &mut [])? };
    now = f::time(&[]);
    let _ = { let __m95 = { let __m94 = db.clone(); rt::call(&__m94, "prepare", &mut [v("INSERT INTO replies (topic, body, name, ip, at) VALUES (?, ?, ?, ?, ?)")])? }; rt::call(&__m95, "execute", &mut [arr([(None, id.clone()), (None, body.clone()), (None, n.clone()), (None, ip.clone()), (None, now.clone())])])? };
    rid = Value::Int(({ let __m96 = db.clone(); rt::call(&__m96, "lastInsertId", &mut [])? }).int());
    let _ = { let __m98 = { let __m97 = db.clone(); rt::call(&__m97, "prepare", &mut [v("UPDATE topics SET replies = replies + 1, last_at = ? WHERE id = ?")])? }; rt::call(&__m98, "execute", &mut [arr([(None, now.clone()), (None, id.clone())])])? };
    let _ = { let __m100 = { let __m99 = db.clone(); rt::call(&__m99, "prepare", &mut [v("INSERT INTO posts (ip, at) VALUES (?, ?)")])? }; rt::call(&__m100, "execute", &mut [arr([(None, ip.clone()), (None, now.clone())])])? };
    let _ = { let __m102 = { let __m101 = db.clone(); rt::call(&__m101, "prepare", &mut [v("DELETE FROM posts WHERE at < ?")])? }; rt::call(&__m102, "execute", &mut [arr([(None, (now.clone()).sub(&(Value::Int(86400))))])])? };
    let _ = { let __f103 = remember.clone(); rt::invoke(&__f103, &mut [n.clone()])? };
    let _ = { let __f104 = go.clone(); rt::invoke(&__f104, &mut [((((B.clone()).concat(&(v("board/t/")))).concat(&(id.clone()))).concat(&(v("#r")))).concat(&(rid.clone()))])? };
    }
    sub = (v("/t/")).concat(&(id.clone()));
    }
    title = rt::idx(&L.clone(), &v("title"))?;
    body = v("");
    savedName = ({ let __t105 = rt::idx(&rt::cell("_COOKIE"), &v("board_name"))?; if __t105.is_null() { v("") } else { __t105 } }).strval();
    form = { let e = e.clone(); let L = L.clone(); let csrf = csrf.clone(); let groups = groups.clone(); let savedName = savedName.clone(); let admin = admin.clone(); let th = th.clone(); let __ctx106 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx106;     let mut action: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut topic: Value = match a_.get(1) { Some(x) => x.clone(), None => NULL };
    let mut grp: Value = match a_.get(2) { Some(x) => x.clone(), None => v("") };
let mut e = e.clone(); let mut L = L.clone(); let mut csrf = csrf.clone(); let mut groups = groups.clone(); let mut savedName = savedName.clone(); let mut admin = admin.clone(); let mut th = th.clone(); let mut g: Value = NULL; let mut h: Value = NULL; let mut now: Value = NULL; 
    now = ((f::time(&[])).mul(&(Value::Int(100)))).add(&(hash::random_int(&[Value::Int(0), Value::Int(99)])?));
    h = ((v("<form class=\"board-form\" method=\"post\" action=\"")).concat(&({ let __f107 = e.clone(); rt::invoke(&__f107, &mut [action.clone()])? }))).concat(&(v("\">")));
    let _ = { let __v108 = ((((v("<input type=\"hidden\" name=\"csrf\" value=\"")).concat(&({ let __f109 = e.clone(); rt::invoke(&__f109, &mut [csrf.clone()])? }))).concat(&(v("\"><input type=\"hidden\" name=\"t\" value=\"")))).concat(&(now.clone()))).concat(&(v("\">"))); h.append(&__v108) };
    let _ = { let __v110 = v("<label class=\"hp\" aria-hidden=\"true\">Website<input name=\"website\" tabindex=\"-1\" autocomplete=\"off\"></label>"); h.append(&__v110) };
    if (topic.clone()).truthy() {
    let _ = { let __v111 = ((v("<label>")).concat(&({ let __f112 = e.clone(); rt::invoke(&__f112, &mut [rt::idx(&L.clone(), &v("group"))?])? }))).concat(&(v("<select name=\"grp\">"))); h.append(&__v111) };
    '__l113: for (__k114, __v115) in rt::each(&groups.clone())? {
    g = __v115;
    if (Value::Bool((rt::idx(&g.clone(), &v("admin"))?).truthy() && (Value::Bool(!(admin.clone()).truthy())).truthy())).truthy() {
    continue '__l113;
    }
    let _ = { let __v116 = ((((((v("<option value=\"")).concat(&({ let __f117 = e.clone(); rt::invoke(&__f117, &mut [rt::idx(&g.clone(), &v("key"))?])? }))).concat(&(v("\"")))).concat(&((if (Value::Bool((rt::idx(&g.clone(), &v("key"))?).same(&(grp.clone())))).truthy() { v(" selected") } else { v("") })))).concat(&(v(">")))).concat(&({ let __f118 = e.clone(); rt::invoke(&__f118, &mut [rt::idx(&g.clone(), &v("name"))?])? }))).concat(&(v("</option>"))); h.append(&__v116) };
    }
    let _ = { let __v119 = v("</select></label>"); h.append(&__v119) };
    let _ = { let __v120 = ((v("<label>")).concat(&({ let __f121 = e.clone(); rt::invoke(&__f121, &mut [rt::idx(&L.clone(), &v("subject"))?])? }))).concat(&(v("<input name=\"title\" maxlength=\"120\" required></label>"))); h.append(&__v120) };
    }
    let _ = { let __v122 = ((((((v("<label>")).concat(&({ let __f123 = e.clone(); rt::invoke(&__f123, &mut [rt::idx(&L.clone(), &v("body"))?])? }))).concat(&(v("<textarea name=\"body\" rows=\"")))).concat(&((if (topic.clone()).truthy() { Value::Int(8) } else { Value::Int(5) })))).concat(&(v("\" maxlength=\"8000\" required></textarea><small>")))).concat(&({ let __f124 = e.clone(); rt::invoke(&__f124, &mut [rt::idx(&L.clone(), &v("code"))?])? }))).concat(&(v("</small></label>"))); h.append(&__v122) };
    let _ = { let __v125 = ((((v("<div class=\"row\"><label>")).concat(&({ let __f126 = e.clone(); rt::invoke(&__f126, &mut [rt::idx(&L.clone(), &v("name"))?])? }))).concat(&(v("<input name=\"name\" maxlength=\"40\" value=\"")))).concat(&({ let __f127 = e.clone(); rt::invoke(&__f127, &mut [savedName.clone()])? }))).concat(&(v("\" autocomplete=\"nickname\"></label>"))); h.append(&__v125) };
    if (Value::Bool(!(admin.clone()).truthy())).truthy() {
    let _ = { let __v128 = ((((((v("<label class=\"cap\">")).concat(&({ let __f129 = e.clone(); rt::invoke(&__f129, &mut [rt::idx(&L.clone(), &v("cap"))?])? }))).concat(&(v(": ")))).concat(&({ let __f130 = e.clone(); rt::invoke(&__f130, &mut [fn_board_question(&Ctx::NONE, &mut [th.clone(), now.clone()])?])? }))).concat(&(v("<input name=\"cap\" inputmode=\"numeric\" maxlength=\"3\" required autocomplete=\"off\" placeholder=\"")))).concat(&({ let __f131 = e.clone(); rt::invoke(&__f131, &mut [rt::idx(&L.clone(), &v("capHint"))?])? }))).concat(&(v("\"></label>"))); h.append(&__v128) };
    }
    let _ = { let __v132 = ((v("<button class=\"btn btn-primary\" type=\"submit\"><i class=\"ti ti-send\"></i> ")).concat(&({ let __f133 = e.clone(); rt::invoke(&__f133, &mut [(if (topic.clone()).truthy() { rt::idx(&L.clone(), &v("post"))? } else { rt::idx(&L.clone(), &v("send"))? })])? }))).concat(&(v("</button></div>"))); h.append(&__v132) };
    let _ = { let __v134 = ((v("<p class=\"rules\">")).concat(&({ let __f135 = e.clone(); rt::invoke(&__f135, &mut [rt::idx(&L.clone(), &v("rules"))?])? }))).concat(&(v("</p></form>"))); h.append(&__v134) };
    return Ok(h.clone());
    Ok(NULL) }) };
    dialog = { let e = e.clone(); let L = L.clone(); let error = error.clone(); let __ctx136 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx136;     let mut heading: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut inside: Value = match a_.get(1) { Some(x) => x.clone(), None => NULL };
let mut e = e.clone(); let mut L = L.clone(); let mut error = error.clone(); let mut show: Value = NULL; 
    show = Value::Bool((rt::cell(&error)).truthy() || (Value::Bool(!(rt::idx(&rt::cell("_GET"), &v("write"))?).is_null())).truthy());
    return Ok((((((((((v("<dialog class=\"board-dialog\" id=\"write\"")).concat(&((if (show.clone()).truthy() { v(" data-show") } else { v("") })))).concat(&(v("><div class=\"dlg-head\"><h2>")))).concat(&({ let __f137 = e.clone(); rt::invoke(&__f137, &mut [heading.clone()])? }))).concat(&(v("</h2><button type=\"button\" class=\"dlg-x\" data-close aria-label=\"")))).concat(&({ let __f138 = e.clone(); rt::invoke(&__f138, &mut [rt::idx(&L.clone(), &v("close"))?])? }))).concat(&(v("\"><i class=\"ti ti-x\"></i></button></div>")))).concat(&((if (rt::cell(&error)).truthy() { ((v("<p class=\"err\">")).concat(&({ let __f139 = e.clone(); rt::invoke(&__f139, &mut [rt::cell(&error)])? }))).concat(&(v("</p>"))) } else { v("") })))).concat(&(inside.clone()))).concat(&(v("</dialog>"))));
    Ok(NULL) }) };
    opener = { let e = e.clone(); let __ctx140 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx140;     let mut label: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut icon: Value = match a_.get(1) { Some(x) => x.clone(), None => v("ti-plus") };
let mut e = e.clone(); Ok(((((v("<button type=\"button\" class=\"btn btn-primary\" data-open=\"write\"><i class=\"ti ")).concat(&(icon.clone()))).concat(&(v("\"></i> ")))).concat(&({ let __f141 = e.clone(); rt::invoke(&__f141, &mut [label.clone()])? }))).concat(&(v("</button>")))) }) };
    del = { let e = e.clone(); let L = L.clone(); let csrf = csrf.clone(); let B = B.clone(); let __ctx142 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx142;     let mut kind: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
    let mut id: Value = match a_.get(1) { Some(x) => x.clone(), None => NULL };
    let mut back: Value = match a_.get(2) { Some(x) => x.clone(), None => NULL };
let mut e = e.clone(); let mut L = L.clone(); let mut csrf = csrf.clone(); let mut B = B.clone(); 
    return Ok(((((((((((((((v("<form class=\"del\" method=\"post\" action=\"")).concat(&({ let __f143 = e.clone(); rt::invoke(&__f143, &mut [(B.clone()).concat(&(v("board/admin/delete")))])? }))).concat(&(v("\" onsubmit=\"return confirm('")))).concat(&({ let __f144 = e.clone(); rt::invoke(&__f144, &mut [rt::idx(&L.clone(), &v("sure"))?])? }))).concat(&(v("')\"><input type=\"hidden\" name=\"csrf\" value=\"")))).concat(&({ let __f145 = e.clone(); rt::invoke(&__f145, &mut [csrf.clone()])? }))).concat(&(v("\"><input type=\"hidden\" name=\"do\" value=\"delete\"><input type=\"hidden\" name=\"kind\" value=\"")))).concat(&(kind.clone()))).concat(&(v("\"><input type=\"hidden\" name=\"id\" value=\"")))).concat(&(id.clone()))).concat(&(v("\"><input type=\"hidden\" name=\"back\" value=\"")))).concat(&({ let __f146 = e.clone(); rt::invoke(&__f146, &mut [back.clone()])? }))).concat(&(v("\"><button type=\"submit\" class=\"btn-del\"><i class=\"ti ti-trash\"></i> ")))).concat(&({ let __f147 = e.clone(); rt::invoke(&__f147, &mut [rt::idx(&L.clone(), &v("delete"))?])? }))).concat(&(v("</button></form>"))));
    Ok(NULL) }) };
    row = { let e = e.clone(); let L = L.clone(); let B = B.clone(); let th = th.clone(); let groups = groups.clone(); let __ctx148 = ctx.clone(); func_r(move |a_: &mut [Value]| -> R { let ctx = &__ctx148;     let mut t: Value = match a_.get(0) { Some(x) => x.clone(), None => NULL };
let mut e = e.clone(); let mut L = L.clone(); let mut B = B.clone(); let mut th = th.clone(); let mut groups = groups.clone(); let mut g: Value = NULL; 
    g = { let __t149 = rt::idx(&groups.clone(), &rt::idx(&t.clone(), &v("grp"))?)?; if __t149.is_null() { NULL } else { __t149 } };
    return Ok((((((((((((((((v("<a class=\"topic\" href=\"")).concat(&({ let __f150 = e.clone(); rt::invoke(&__f150, &mut [((B.clone()).concat(&(v("board/t/")))).concat(&(rt::idx(&t.clone(), &v("id"))?))])? }))).concat(&(v("\"><span class=\"t-title\">")))).concat(&({ let __f151 = e.clone(); rt::invoke(&__f151, &mut [rt::idx(&t.clone(), &v("title"))?])? }))).concat(&(v("</span><span class=\"t-meta\">")))).concat(&((if (g.clone()).truthy() { ((((v("<span class=\"t-grp\"><i class=\"ti ")).concat(&({ let __f152 = e.clone(); rt::invoke(&__f152, &mut [rt::idx(&g.clone(), &v("icon"))?])? }))).concat(&(v("\"></i> ")))).concat(&({ let __f153 = e.clone(); rt::invoke(&__f153, &mut [rt::idx(&g.clone(), &v("name"))?])? }))).concat(&(v("</span> · "))) } else { v("") })))).concat(&({ let __f154 = e.clone(); rt::invoke(&__f154, &mut [rt::idx(&L.clone(), &v("by"))?])? }))).concat(&(v(" ")))).concat(&({ let __f155 = e.clone(); rt::invoke(&__f155, &mut [rt::idx(&t.clone(), &v("name"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f156 = e.clone(); rt::invoke(&__f156, &mut [fn_board_ago(&Ctx::NONE, &mut [Value::Int((rt::idx(&t.clone(), &v("last_at"))?).int()), th.clone()])?])? }))).concat(&(v("</span><span class=\"t-count\">")))).concat(&(Value::Int((rt::idx(&t.clone(), &v("replies"))?).int())))).concat(&(v(" <small>")))).concat(&({ let __f157 = e.clone(); rt::invoke(&__f157, &mut [rt::idx(&L.clone(), &v("replies"))?])? }))).concat(&(v("</small></span></a>"))));
    Ok(NULL) }) };
    if (Value::Bool((Value::Bool((sub.clone()).same(&(v("/admin"))))).truthy() || (f::str_starts_with(&[sub.clone(), v("/admin/")])).truthy())).truthy() {
    title = ((rt::idx(&L.clone(), &v("admin"))?).concat(&(v(" - ")))).concat(&(rt::idx(&L.clone(), &v("title"))?));
    if (Value::Bool(!(admin.clone()).truthy())).truthy() {
    let _ = { let __v158 = (((v("<h1>")).concat(&({ let __f159 = e.clone(); rt::invoke(&__f159, &mut [rt::idx(&L.clone(), &v("admin"))?])? }))).concat(&(v("</h1>")))).concat(&((if (rt::cell(&error)).truthy() { ((v("<p class=\"err\">")).concat(&({ let __f160 = e.clone(); rt::invoke(&__f160, &mut [rt::cell(&error)])? }))).concat(&(v("</p>"))) } else { v("") }))); body.append(&__v158) };
    let _ = { let __v161 = ((((v("<form class=\"board-form narrow\" method=\"post\" action=\"")).concat(&({ let __f162 = e.clone(); rt::invoke(&__f162, &mut [(B.clone()).concat(&(v("board/admin")))])? }))).concat(&(v("\"><input type=\"hidden\" name=\"csrf\" value=\"")))).concat(&({ let __f163 = e.clone(); rt::invoke(&__f163, &mut [csrf.clone()])? }))).concat(&(v("\"><input type=\"hidden\" name=\"do\" value=\"login\">"))); body.append(&__v161) };
    let _ = { let __v164 = ((((v("<label>")).concat(&({ let __f165 = e.clone(); rt::invoke(&__f165, &mut [rt::idx(&L.clone(), &v("user"))?])? }))).concat(&(v("<input name=\"user\" autocomplete=\"username\" required></label><label>")))).concat(&({ let __f166 = e.clone(); rt::invoke(&__f166, &mut [rt::idx(&L.clone(), &v("pass"))?])? }))).concat(&(v("<input name=\"pass\" type=\"password\" autocomplete=\"current-password\" required></label>"))); body.append(&__v164) };
    let _ = { let __v167 = ((v("<button class=\"btn btn-primary\" type=\"submit\">")).concat(&({ let __f168 = e.clone(); rt::invoke(&__f168, &mut [rt::idx(&L.clone(), &v("login"))?])? }))).concat(&(v("</button></form>"))); body.append(&__v167) };
    } else {
    let _ = { let __v169 = ((((((((((v("<div class=\"board-head\"><h1>")).concat(&({ let __f170 = e.clone(); rt::invoke(&__f170, &mut [rt::idx(&L.clone(), &v("admin"))?])? }))).concat(&(v("</h1><form method=\"post\" action=\"")))).concat(&({ let __f171 = e.clone(); rt::invoke(&__f171, &mut [(B.clone()).concat(&(v("board/admin")))])? }))).concat(&(v("\"><input type=\"hidden\" name=\"csrf\" value=\"")))).concat(&({ let __f172 = e.clone(); rt::invoke(&__f172, &mut [csrf.clone()])? }))).concat(&(v("\"><input type=\"hidden\" name=\"do\" value=\"logout\"><button class=\"btn btn-ghost\" type=\"submit\">")))).concat(&({ let __f173 = e.clone(); rt::invoke(&__f173, &mut [admin.clone()])? }))).concat(&(v(" · ")))).concat(&({ let __f174 = e.clone(); rt::invoke(&__f174, &mut [rt::idx(&L.clone(), &v("logout"))?])? }))).concat(&(v("</button></form></div>"))); body.append(&__v169) };
    let _ = { let __v175 = ((v("<h2>")).concat(&({ let __f176 = e.clone(); rt::invoke(&__f176, &mut [rt::idx(&L.clone(), &v("latest"))?])? }))).concat(&(v("</h2><div class=\"admin-list\">"))); body.append(&__v175) };
    '__l177: for (__k178, __v179) in rt::each(&{ let __m180 = db.clone(); rt::call(&__m180, "query", &mut [v("SELECT * FROM topics ORDER BY at DESC LIMIT 100")])? })? {
    t = __v179;
    let _ = { let __v181 = ((((((((((((((v("<div class=\"admin-item\"><div><a href=\"")).concat(&({ let __f182 = e.clone(); rt::invoke(&__f182, &mut [((B.clone()).concat(&(v("board/t/")))).concat(&(rt::idx(&t.clone(), &v("id"))?))])? }))).concat(&(v("\"><b>")))).concat(&({ let __f183 = e.clone(); rt::invoke(&__f183, &mut [rt::idx(&t.clone(), &v("title"))?])? }))).concat(&(v("</b></a><div class=\"t-meta\">")))).concat(&({ let __f184 = e.clone(); rt::invoke(&__f184, &mut [rt::idx(&t.clone(), &v("name"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f185 = e.clone(); rt::invoke(&__f185, &mut [rt::idx(&t.clone(), &v("ip"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f186 = e.clone(); rt::invoke(&__f186, &mut [fn_board_ago(&Ctx::NONE, &mut [Value::Int((rt::idx(&t.clone(), &v("at"))?).int()), th.clone()])?])? }))).concat(&(v("</div><div class=\"excerpt\">")))).concat(&({ let __f187 = e.clone(); rt::invoke(&__f187, &mut [f::mb_substr(&[rt::idx(&t.clone(), &v("body"))?, Value::Int(0), Value::Int(200)])])? }))).concat(&(v("</div></div>")))).concat(&({ let __f188 = del.clone(); rt::invoke(&__f188, &mut [v("topic"), Value::Int((rt::idx(&t.clone(), &v("id"))?).int()), (B.clone()).concat(&(v("board/admin")))])? }))).concat(&(v("</div>"))); body.append(&__v181) };
    }
    let _ = { let __v189 = ((v("</div><h2>")).concat(&({ let __f190 = e.clone(); rt::invoke(&__f190, &mut [rt::idx(&L.clone(), &v("recentReplies"))?])? }))).concat(&(v("</h2><div class=\"admin-list\">"))); body.append(&__v189) };
    '__l191: for (__k192, __v193) in rt::each(&{ let __m194 = db.clone(); rt::call(&__m194, "query", &mut [v("SELECT r.*, t.title FROM replies r JOIN topics t ON t.id = r.topic ORDER BY r.at DESC LIMIT 100")])? })? {
    r = __v193;
    let _ = { let __v195 = ((((((((((((((v("<div class=\"admin-item\"><div><a href=\"")).concat(&({ let __f196 = e.clone(); rt::invoke(&__f196, &mut [((((B.clone()).concat(&(v("board/t/")))).concat(&(rt::idx(&r.clone(), &v("topic"))?))).concat(&(v("#r")))).concat(&(rt::idx(&r.clone(), &v("id"))?))])? }))).concat(&(v("\">")))).concat(&({ let __f197 = e.clone(); rt::invoke(&__f197, &mut [rt::idx(&r.clone(), &v("title"))?])? }))).concat(&(v("</a><div class=\"t-meta\">")))).concat(&({ let __f198 = e.clone(); rt::invoke(&__f198, &mut [rt::idx(&r.clone(), &v("name"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f199 = e.clone(); rt::invoke(&__f199, &mut [rt::idx(&r.clone(), &v("ip"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f200 = e.clone(); rt::invoke(&__f200, &mut [fn_board_ago(&Ctx::NONE, &mut [Value::Int((rt::idx(&r.clone(), &v("at"))?).int()), th.clone()])?])? }))).concat(&(v("</div><div class=\"excerpt\">")))).concat(&({ let __f201 = e.clone(); rt::invoke(&__f201, &mut [f::mb_substr(&[rt::idx(&r.clone(), &v("body"))?, Value::Int(0), Value::Int(200)])])? }))).concat(&(v("</div></div>")))).concat(&({ let __f202 = del.clone(); rt::invoke(&__f202, &mut [v("reply"), Value::Int((rt::idx(&r.clone(), &v("id"))?).int()), (B.clone()).concat(&(v("board/admin")))])? }))).concat(&(v("</div>"))); body.append(&__v195) };
    }
    let _ = { let __v203 = v("</div>"); body.append(&__v203) };
    }
    } else if ({ let mut __a204: Vec<Value> = vec![v("~^/t/(\\d+)$~"), sub.clone(), m.clone()]; let __r205 = rt::fcall("preg_match", &mut __a204)?; if let Some(__b) = __a204.get(2) { m = __b.clone(); } __r205 }).truthy() {
    id = Value::Int((rt::idx(&m.clone(), &Value::Int(1))?).int());
    q = { let __m206 = db.clone(); rt::call(&__m206, "prepare", &mut [v("SELECT * FROM topics WHERE id = ?")])? };
    let _ = { let __m207 = q.clone(); rt::call(&__m207, "execute", &mut [arr([(None, id.clone())])])? };
    t = { let __m208 = q.clone(); rt::call(&__m208, "fetch", &mut [])? };
    if (Value::Bool(!(t.clone()).truthy())).truthy() {
    let _ = sapi::http_response_code(&[Value::Int(404)]);
    let _ = { let __v209 = ((((((v("<p class=\"err\">")).concat(&({ let __f210 = e.clone(); rt::invoke(&__f210, &mut [rt::idx(&L.clone(), &v("notFound"))?])? }))).concat(&(v("</p><p><a href=\"")))).concat(&({ let __f211 = e.clone(); rt::invoke(&__f211, &mut [(B.clone()).concat(&(v("board")))])? }))).concat(&(v("\">")))).concat(&({ let __f212 = e.clone(); rt::invoke(&__f212, &mut [rt::idx(&L.clone(), &v("back"))?])? }))).concat(&(v("</a></p>"))); body.append(&__v209) };
    } else {
    if (Value::Bool(!(super::public_index::fn_is_bot(&Ctx::NONE, &mut [])?).truthy())).truthy() {
    let _ = { let __m214 = { let __m213 = db.clone(); rt::call(&__m213, "prepare", &mut [v("UPDATE topics SET views = views + 1 WHERE id = ?")])? }; rt::call(&__m214, "execute", &mut [arr([(None, id.clone())])])? };
    }
    g = { let __t215 = rt::idx(&groups.clone(), &rt::idx(&t.clone(), &v("grp"))?)?; if __t215.is_null() { arr([(Some(v("name")), rt::idx(&t.clone(), &v("grp"))?), (Some(v("icon")), v("ti-folder")), (Some(v("key")), rt::idx(&t.clone(), &v("grp"))?)]) } else { __t215 } };
    title = ((rt::idx(&t.clone(), &v("title"))?).concat(&(v(" - ")))).concat(&(rt::idx(&L.clone(), &v("title"))?));
    let _ = { let __v216 = ((((((((((v("<nav class=\"crumbs\"><a href=\"")).concat(&({ let __f217 = e.clone(); rt::invoke(&__f217, &mut [(B.clone()).concat(&(v("board")))])? }))).concat(&(v("\">")))).concat(&({ let __f218 = e.clone(); rt::invoke(&__f218, &mut [rt::idx(&L.clone(), &v("title"))?])? }))).concat(&(v("</a> › <a href=\"")))).concat(&({ let __f219 = e.clone(); rt::invoke(&__f219, &mut [((B.clone()).concat(&(v("board/c/")))).concat(&(rt::idx(&g.clone(), &v("key"))?))])? }))).concat(&(v("\"><i class=\"ti ")))).concat(&({ let __f220 = e.clone(); rt::invoke(&__f220, &mut [rt::idx(&g.clone(), &v("icon"))?])? }))).concat(&(v("\"></i> ")))).concat(&({ let __f221 = e.clone(); rt::invoke(&__f221, &mut [rt::idx(&g.clone(), &v("name"))?])? }))).concat(&(v("</a></nav>"))); body.append(&__v216) };
    let _ = { let __v222 = ((((((((((((((v("<article class=\"post first\"><h1>")).concat(&({ let __f223 = e.clone(); rt::invoke(&__f223, &mut [rt::idx(&t.clone(), &v("title"))?])? }))).concat(&(v("</h1><div class=\"t-meta\">")))).concat(&({ let __f224 = e.clone(); rt::invoke(&__f224, &mut [rt::idx(&t.clone(), &v("name"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f225 = e.clone(); rt::invoke(&__f225, &mut [fn_board_ago(&Ctx::NONE, &mut [Value::Int((rt::idx(&t.clone(), &v("at"))?).int()), th.clone()])?])? }))).concat(&(v(" · ")))).concat(&((Value::Int((rt::idx(&t.clone(), &v("views"))?).int())).add(&(Value::Int(1)))))).concat(&(v(" ")))).concat(&({ let __f226 = e.clone(); rt::invoke(&__f226, &mut [rt::idx(&L.clone(), &v("views"))?])? }))).concat(&(v("</div><div class=\"post-body\">")))).concat(&(fn_board_text(&Ctx::NONE, &mut [rt::idx(&t.clone(), &v("body"))?])?))).concat(&(v("</div>")))).concat(&((if (admin.clone()).truthy() { { let __f227 = del.clone(); rt::invoke(&__f227, &mut [v("topic"), id.clone(), ((B.clone()).concat(&(v("board/c/")))).concat(&(rt::idx(&g.clone(), &v("key"))?))])? } } else { v("") })))).concat(&(v("</article>"))); body.append(&__v222) };
    r = { let __m228 = db.clone(); rt::call(&__m228, "prepare", &mut [v("SELECT * FROM replies WHERE topic = ? ORDER BY id")])? };
    let _ = { let __m229 = r.clone(); rt::call(&__m229, "execute", &mut [arr([(None, id.clone())])])? };
    n = Value::Int(0);
    '__l230: for (__k231, __v232) in rt::each(&r.clone())? {
    reply = __v232;
    n = (n.clone()).add(&Value::Int(1));
    let _ = { let __v233 = ((((((((((((v("<article class=\"post\" id=\"r")).concat(&(Value::Int((rt::idx(&reply.clone(), &v("id"))?).int())))).concat(&(v("\"><div class=\"t-meta\"><b>#")))).concat(&(n.clone()))).concat(&(v("</b> ")))).concat(&({ let __f234 = e.clone(); rt::invoke(&__f234, &mut [rt::idx(&reply.clone(), &v("name"))?])? }))).concat(&(v(" · ")))).concat(&({ let __f235 = e.clone(); rt::invoke(&__f235, &mut [fn_board_ago(&Ctx::NONE, &mut [Value::Int((rt::idx(&reply.clone(), &v("at"))?).int()), th.clone()])?])? }))).concat(&(v("</div><div class=\"post-body\">")))).concat(&(fn_board_text(&Ctx::NONE, &mut [rt::idx(&reply.clone(), &v("body"))?])?))).concat(&(v("</div>")))).concat(&((if (admin.clone()).truthy() { { let __f236 = del.clone(); rt::invoke(&__f236, &mut [v("reply"), Value::Int((rt::idx(&reply.clone(), &v("id"))?).int()), ((B.clone()).concat(&(v("board/t/")))).concat(&(id.clone()))])? } } else { v("") })))).concat(&(v("</article>"))); body.append(&__v233) };
    }
    let _ = { let __v237 = (((v("<div class=\"reply-bar\">")).concat(&({ let __f238 = opener.clone(); rt::invoke(&__f238, &mut [rt::idx(&L.clone(), &v("reply"))?, v("ti-message-reply")])? }))).concat(&(v("</div>")))).concat(&({ let __f239 = dialog.clone(); rt::invoke(&__f239, &mut [rt::idx(&L.clone(), &v("reply"))?, { let __f240 = form.clone(); rt::invoke(&__f240, &mut [(((B.clone()).concat(&(v("board/t/")))).concat(&(id.clone()))).concat(&(v("/reply"))), v(false)])? }])? })); body.append(&__v237) };
    }
    } else if (Value::Bool(({ let mut __a241: Vec<Value> = vec![v("~^/c/([a-z]+)$~"), sub.clone(), m.clone()]; let __r242 = rt::fcall("preg_match", &mut __a241)?; if let Some(__b) = __a241.get(2) { m = __b.clone(); } __r242 }).truthy() && (Value::Bool(!(rt::idx(&groups.clone(), &rt::idx(&m.clone(), &Value::Int(1))?)?).is_null())).truthy())).truthy() {
    g = rt::idx(&groups.clone(), &rt::idx(&m.clone(), &Value::Int(1))?)?;
    page = f::max(&[Value::Int(1), Value::Int(({ let __t243 = rt::idx(&rt::cell("_GET"), &v("p"))?; if __t243.is_null() { Value::Int(1) } else { __t243 } }).int())]);
    title = ((rt::idx(&g.clone(), &v("name"))?).concat(&(v(" - ")))).concat(&(rt::idx(&L.clone(), &v("title"))?));
    let _ = { let __v244 = ((((((v("<nav class=\"crumbs\"><a href=\"")).concat(&({ let __f245 = e.clone(); rt::invoke(&__f245, &mut [(B.clone()).concat(&(v("board")))])? }))).concat(&(v("\">")))).concat(&({ let __f246 = e.clone(); rt::invoke(&__f246, &mut [rt::idx(&L.clone(), &v("title"))?])? }))).concat(&(v("</a> › ")))).concat(&({ let __f247 = e.clone(); rt::invoke(&__f247, &mut [rt::idx(&g.clone(), &v("name"))?])? }))).concat(&(v("</nav>"))); body.append(&__v244) };
    let _ = { let __v248 = ((((((((v("<div class=\"board-head\"><h1><i class=\"ti ")).concat(&({ let __f249 = e.clone(); rt::invoke(&__f249, &mut [rt::idx(&g.clone(), &v("icon"))?])? }))).concat(&(v("\"></i> ")))).concat(&({ let __f250 = e.clone(); rt::invoke(&__f250, &mut [rt::idx(&g.clone(), &v("name"))?])? }))).concat(&(v("</h1>")))).concat(&((if (Value::Bool((Value::Bool(!(rt::idx(&g.clone(), &v("admin"))?).truthy())).truthy() || (admin.clone()).truthy())).truthy() { { let __f251 = opener.clone(); rt::invoke(&__f251, &mut [rt::idx(&L.clone(), &v("new"))?])? } } else { v("") })))).concat(&(v("</div><p class=\"sub\">")))).concat(&({ let __f252 = e.clone(); rt::invoke(&__f252, &mut [rt::idx(&g.clone(), &v("about"))?])? }))).concat(&(v("</p>"))); body.append(&__v248) };
    q = { let __m253 = db.clone(); rt::call(&__m253, "prepare", &mut [v("SELECT * FROM topics WHERE grp = ? ORDER BY last_at DESC LIMIT 31 OFFSET ?")])? };
    let _ = { let __m254 = q.clone(); rt::call(&__m254, "execute", &mut [arr([(None, rt::idx(&g.clone(), &v("key"))?), (None, ((page.clone()).sub(&(Value::Int(1)))).mul(&(Value::Int(30))))])])? };
    list = { let __m255 = q.clone(); rt::call(&__m255, "fetchAll", &mut [])? };
    let _ = { let __v256 = ((v("<div class=\"topics\">")).concat(&((if (list.clone()).truthy() { f::implode(&[v(""), f::array_map(&[row.clone(), f::array_slice(&[list.clone(), Value::Int(0), Value::Int(30)])])?]) } else { ((v("<p class=\"none\">")).concat(&({ let __f257 = e.clone(); rt::invoke(&__f257, &mut [rt::idx(&L.clone(), &v("none"))?])? }))).concat(&(v("</p>"))) })))).concat(&(v("</div>"))); body.append(&__v256) };
    if (Value::Bool((Value::Bool((page.clone()).gt(&(Value::Int(1))))).truthy() || (Value::Bool((f::count(&[list.clone()])).gt(&(Value::Int(30))))).truthy())).truthy() {
    let _ = { let __v258 = ((((((((v("<nav class=\"pages\">")).concat(&((if (Value::Bool((page.clone()).gt(&(Value::Int(1))))).truthy() { ((v("<a href=\"?p=")).concat(&((page.clone()).sub(&(Value::Int(1)))))).concat(&(v("\">‹</a>"))) } else { v("") })))).concat(&(v("<span>")))).concat(&({ let __f259 = e.clone(); rt::invoke(&__f259, &mut [rt::idx(&L.clone(), &v("page"))?])? }))).concat(&(v(" ")))).concat(&(page.clone()))).concat(&(v("</span>")))).concat(&((if (Value::Bool((f::count(&[list.clone()])).gt(&(Value::Int(30))))).truthy() { ((v("<a href=\"?p=")).concat(&((page.clone()).add(&(Value::Int(1)))))).concat(&(v("\">›</a>"))) } else { v("") })))).concat(&(v("</nav>"))); body.append(&__v258) };
    }
    if (Value::Bool((Value::Bool(!(rt::idx(&g.clone(), &v("admin"))?).truthy())).truthy() || (admin.clone()).truthy())).truthy() {
    let _ = { let __v260 = { let __f261 = dialog.clone(); rt::invoke(&__f261, &mut [rt::idx(&L.clone(), &v("new"))?, { let __f262 = form.clone(); rt::invoke(&__f262, &mut [(B.clone()).concat(&(v("board/new"))), v(true), rt::idx(&g.clone(), &v("key"))?])? }])? }; body.append(&__v260) };
    }
    } else {
    counts = arr([]);
    '__l263: for (__k264, __v265) in rt::each(&{ let __m266 = db.clone(); rt::call(&__m266, "query", &mut [v("SELECT grp, COUNT(*) n, MAX(last_at) last FROM topics GROUP BY grp")])? })? {
    c = __v265;
    let __k267 = rt::idx(&c.clone(), &v("grp"))?; { let __w268 = c.clone(); rt::set_path(&mut counts, &[K::Key(__k267.clone())], __w268)?; }
    }
    let _ = { let __v269 = ((((((v("<div class=\"board-head\"><div><h1>")).concat(&({ let __f270 = e.clone(); rt::invoke(&__f270, &mut [rt::idx(&L.clone(), &v("title"))?])? }))).concat(&(v("</h1><p class=\"sub\">")))).concat(&({ let __f271 = e.clone(); rt::invoke(&__f271, &mut [rt::idx(&L.clone(), &v("lead"))?])? }))).concat(&(v("</p></div>")))).concat(&({ let __f272 = opener.clone(); rt::invoke(&__f272, &mut [rt::idx(&L.clone(), &v("new"))?])? }))).concat(&(v("</div>"))); body.append(&__v269) };
    let _ = { let __v273 = v("<div class=\"groups\">"); body.append(&__v273) };
    '__l274: for (__k275, __v276) in rt::each(&groups.clone())? {
    g = __v276;
    c = { let __t277 = rt::idx(&counts.clone(), &rt::idx(&g.clone(), &v("key"))?)?; if __t277.is_null() { NULL } else { __t277 } };
    let _ = { let __v278 = ((((((((((((v("<a class=\"group\" href=\"")).concat(&({ let __f279 = e.clone(); rt::invoke(&__f279, &mut [((B.clone()).concat(&(v("board/c/")))).concat(&(rt::idx(&g.clone(), &v("key"))?))])? }))).concat(&(v("\"><i class=\"ti ")))).concat(&({ let __f280 = e.clone(); rt::invoke(&__f280, &mut [rt::idx(&g.clone(), &v("icon"))?])? }))).concat(&(v("\"></i><span><b>")))).concat(&({ let __f281 = e.clone(); rt::invoke(&__f281, &mut [rt::idx(&g.clone(), &v("name"))?])? }))).concat(&(v("</b><small>")))).concat(&({ let __f282 = e.clone(); rt::invoke(&__f282, &mut [rt::idx(&g.clone(), &v("about"))?])? }))).concat(&(v("</small></span><span class=\"g-count\">")))).concat(&(Value::Int(({ let __t283 = rt::idx(&c.clone(), &v("n"))?; if __t283.is_null() { Value::Int(0) } else { __t283 } }).int())))).concat(&(v(" <small>")))).concat(&({ let __f284 = e.clone(); rt::invoke(&__f284, &mut [rt::idx(&L.clone(), &v("topics"))?])? }))).concat(&(v("</small></span></a>"))); body.append(&__v278) };
    }
    let _ = { let __v285 = ((v("</div><h2>")).concat(&({ let __f286 = e.clone(); rt::invoke(&__f286, &mut [rt::idx(&L.clone(), &v("latest"))?])? }))).concat(&(v("</h2>"))); body.append(&__v285) };
    latest = { let __m288 = { let __m287 = db.clone(); rt::call(&__m287, "query", &mut [v("SELECT * FROM topics ORDER BY last_at DESC LIMIT 15")])? }; rt::call(&__m288, "fetchAll", &mut [])? };
    let _ = { let __v289 = ((v("<div class=\"topics\">")).concat(&((if (latest.clone()).truthy() { f::implode(&[v(""), f::array_map(&[row.clone(), latest.clone()])?]) } else { ((v("<p class=\"none\">")).concat(&({ let __f290 = e.clone(); rt::invoke(&__f290, &mut [rt::idx(&L.clone(), &v("none"))?])? }))).concat(&(v("</p>"))) })))).concat(&(v("</div>"))); body.append(&__v289) };
    let _ = { let __v291 = { let __f292 = dialog.clone(); rt::invoke(&__f292, &mut [rt::idx(&L.clone(), &v("new"))?, { let __f293 = form.clone(); rt::invoke(&__f293, &mut [(B.clone()).concat(&(v("board/new"))), v(true), v("start")])? }])? }; body.append(&__v291) };
    }
    let _ = sapi::header(&[v("Content-Type: text/html; charset=utf-8")]);
    let _ = sapi::header(&[v("X-Frame-Options: DENY")]);
    other = (if (th.clone()).truthy() { v("en") } else { v("th") });
    rt::echo(&v("<!doctype html>\n<html lang=\""));
    rt::echo(&(if (th.clone()).truthy() { v("th") } else { v("en") }));
    rt::echo(&v("\">\n<head>\n    <meta charset=\"utf-8\">\n    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n    <title>"));
    rt::echo(&{ let __f294 = e.clone(); rt::invoke(&__f294, &mut [title.clone()])? });
    rt::echo(&v("</title>\n    <meta name=\"robots\" content=\""));
    rt::echo(&(if (f::str_starts_with(&[sub.clone(), v("/admin")])).truthy() { v("noindex, nofollow") } else { v("index, follow") }));
    rt::echo(&v("\">\n    <link rel=\"icon\" href=\""));
    rt::echo(&super::public_index::fn_v_(&Ctx::NONE, &mut [v("logo.svg")])?);
    rt::echo(&v("\" type=\"image/svg+xml\">\n    <link rel=\"stylesheet\" href=\""));
    rt::echo(&super::public_index::fn_v_(&Ctx::NONE, &mut [v("tabler-icons/tabler-icons.min.css")])?);
    rt::echo(&v("\">\n    <link rel=\"stylesheet\" href=\""));
    rt::echo(&super::public_index::fn_v_(&Ctx::NONE, &mut [v("site.css")])?);
    rt::echo(&v("\">\n</head>\n<body class=\"board-page\">\n<header class=\"top\">\n    <div class=\"wrap top-row\">\n        <a class=\"brand\" href=\""));
    rt::echo(&B.clone());
    rt::echo(&v("\"><img src=\""));
    rt::echo(&super::public_index::fn_v_(&Ctx::NONE, &mut [v("logo.svg")])?);
    rt::echo(&v("\" alt=\"\" width=\"34\" height=\"34\"><span><small>MONRAK</small><b>Phai Studio</b></span></a>\n        <nav class=\"nav\">\n            <a href=\""));
    rt::echo(&B.clone());
    rt::echo(&v("\" title=\""));
    rt::echo(&{ let __f295 = e.clone(); rt::invoke(&__f295, &mut [rt::idx(&L.clone(), &v("home"))?])? });
    rt::echo(&v("\"><i class=\"ti ti-home\"></i> <span>"));
    rt::echo(&{ let __f296 = e.clone(); rt::invoke(&__f296, &mut [rt::idx(&L.clone(), &v("home"))?])? });
    rt::echo(&v("</span></a>\n            <a href=\""));
    rt::echo(&B.clone());
    rt::echo(&v("board\" title=\""));
    rt::echo(&{ let __f297 = e.clone(); rt::invoke(&__f297, &mut [rt::idx(&L.clone(), &v("title"))?])? });
    rt::echo(&v("\"><i class=\"ti ti-messages\"></i> <span>"));
    rt::echo(&{ let __f298 = e.clone(); rt::invoke(&__f298, &mut [rt::idx(&L.clone(), &v("title"))?])? });
    rt::echo(&v("</span></a>\n            <a href=\""));
    rt::echo(&B.clone());
    rt::echo(&v("help/\" target=\"_blank\" rel=\"noopener\" title=\""));
    rt::echo(&(if (th.clone()).truthy() { v("คู่มือ") } else { v("Guide") }));
    rt::echo(&v("\"><i class=\"ti ti-book\"></i> <span>"));
    rt::echo(&(if (th.clone()).truthy() { v("คู่มือ") } else { v("Guide") }));
    rt::echo(&v("</span></a>\n            <a class=\"lang\" href=\"?lang="));
    rt::echo(&other.clone());
    rt::echo(&v("\"><i class=\"ti ti-world\"></i> "));
    rt::echo(&(if (th.clone()).truthy() { v("EN") } else { v("ไทย") }));
    rt::echo(&v("</a>\n        </nav>\n    </div>\n</header>\n<main class=\"wrap board\">\n"));
    rt::echo(&body.clone());
    rt::echo(&v("</main>\n<footer class=\"board-foot wrap\"><a href=\""));
    rt::echo(&B.clone());
    rt::echo(&v("board/admin\">"));
    rt::echo(&{ let __f299 = e.clone(); rt::invoke(&__f299, &mut [rt::idx(&L.clone(), &v("admin"))?])? });
    rt::echo(&v("</a></footer>\n<script>\ndocument.querySelectorAll('[data-open]').forEach(b => b.addEventListener('click', () => {\n    const d = document.getElementById(b.dataset.open);\n    d.showModal();\n    const f = d.querySelector('input:not([type=hidden]):not([tabindex=\"-1\"]), textarea');\n    if (f) f.focus();\n}));\ndocument.querySelectorAll('dialog [data-close]').forEach(b => b.addEventListener('click', () => b.closest('dialog').close()));\ndocument.querySelectorAll('dialog').forEach(d => d.addEventListener('click', ev => { if (ev.target === d) d.close(); }));\nconst shown = document.querySelector('dialog[data-show]');\nif (shown) shown.showModal();\n</script>\n</body>\n</html>\n"));
    let _ = rt::exit(&NULL)?;
    Ok(NULL)
}

/// public/board.php itself: what runs when it is included (`require`, `include`).
pub fn __file(ctx: &Ctx, a_: &mut [Value]) -> R {
    let __r = (|| -> R {
    if (Value::Bool(!(rt::fcall("defined", &mut [v("PHAI_SITE")])?).truthy())).truthy() {
    let _ = sapi::http_response_code(&[Value::Int(404)]);
    let _ = rt::exit(&NULL)?;
    }
    Ok(Value::Int(1))
    })();
    if let Some(Value::Array(_)) = a_.first() {
        let mut __s = a_[0].as_array().cloned().unwrap_or_default();
        a_[0] = Value::from(__s);
    }
    __r
}

