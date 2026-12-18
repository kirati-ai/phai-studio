//! The home page: what Phai Studio is, its screens, the Thai guide, the download, what is new.
use crate::phs_site::prelude::*;

pub struct Page {
    pub w: &'static Words,
    pub en: bool,
    pub phone: bool,
    pub r: &'static Release,
    pub c: Counts,
    pub date: String,
}

pub fn load(req: &Request, _db: &Db) -> Result<Page> {
    let en = en(req);
    let r = release();
    Ok(Page { w: words(req), en, phone: is_phone(req), r, c: counts(), date: r.date_for(en) })
}

/// Words that carry HTML (`<b>`, `<a>`, `<br>`), written in this site's own source: shown as they stand.
pub fn html(s: &str) -> Html {
    Html::trusted(s.to_string())
}

/// A sentence with `{version}`, `{mb}`, `{date}`, `{downloads}` filled in.
pub fn fill(s: &str, r: &Release, c: &Counts, date: &str) -> Html {
    Html::trusted(
        s.replace("{version}", &r.version)
            .replace("{mb}", &r.mb())
            .replace("{date}", date)
            .replace("{downloads_fmt}", &thousands(c.downloads))
            .replace("{downloads}", &c.downloads.to_string()),
    )
}

/// The more lines shown beside a screenshot (none for the ones not listed).
pub fn more(list: &'static [(&'static str, &'static [&'static str])], shot: &str) -> &'static [&'static str] {
    list.iter().find(|(k, _)| *k == shot).map(|(_, v)| *v).unwrap_or(&[])
}

/// What a slide's `data-more` carries: its lines as a JSON array.
pub fn more_json(list: &'static [(&'static str, &'static [&'static str])], shot: &str) -> String {
    let mut s = String::from("[");
    for (i, m) in more(list, shot).iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push('"');
        for ch in m.chars() {
            match ch {
                '"' => s.push_str("\\\""),
                '\\' => s.push_str("\\\\"),
                c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
                c => s.push(c),
            }
        }
        s.push('"');
    }
    s.push(']');
    s
}

/// `01`, `02` ...
pub fn two(n: usize) -> String {
    format!("{n:02}")
}

/// `/assets/shots/NAME.jpg?v=...`
pub fn shot(name: &str) -> String {
    BUILD.asset(&format!("/assets/shots/{name}.jpg"))
}
