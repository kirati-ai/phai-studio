//! POST /seen: a visitor, counted once (the `seen` cookie, a year) when a person does something
//! on the home page; robots are counted as nobody. The POST passes phs's CSRF check (the page's
//! script sends `X-CSRF-Token`), so another site cannot count for us.
use crate::phs_site::prelude::*;

pub fn post(req: &Request, _db: &Db) -> Result<Reply> {
    let mut r = Reply::status(204).with("Cache-Control", "no-store");
    if req.cookie("seen").is_none() && !is_bot(req) {
        count(0, 1);
        let secure = if req.header("x-forwarded-proto").is_some_and(|p| p.eq_ignore_ascii_case("https")) { "; Secure" } else { "" };
        r = r.with("Set-Cookie", &format!("seen=1; Max-Age=31536000; Path=/; SameSite=Lax{secure}"));
    }
    Ok(r)
}
