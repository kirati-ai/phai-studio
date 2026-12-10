//! The program's words in Thai. The English is the key. The test fails on a sentence the program
//! shows with no Thai, so none is forgotten.

pub static THAI: &[(&str, &str)] = &[
    ("Device info", "ข้อมูลเครื่อง"),
    ("What this machine is", "ข้อมูลของเครื่องนี้"),
    ("Read again", "อ่านใหม่"),
    ("Value", "ค่า"),
    ("Reading", "ที่อ่านได้"),
    ("What changed (unplug the network, turn the phone, switch tabs, change dark mode...)", "สิ่งที่เปลี่ยน (ถอดเน็ต หมุนจอ สลับแท็บ เปลี่ยนโหมดมืด...)"),
    ("Ready", "พร้อม"),
    ("{0} of {1} values known", "ทราบ {0} จาก {1} ค่า"),
];

/// Thai when the machine's first language is Thai (`--thai` or `--english` to choose); on the web
/// phai-web chooses as the browser asks.
pub fn load() {
    phai_ui::text::add(THAI);
    let args: Vec<String> = std::env::args().collect();
    let thai = if args.iter().any(|a| a == "--thai") {
        true
    } else if args.iter().any(|a| a == "--english") {
        false
    } else {
        phai_ui::device::now().languages.first().is_some_and(|l| l.to_ascii_lowercase().starts_with("th"))
    };
    phai_ui::text::set_thai(thai);
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_sentence_has_thai() {
        phai_ui::text::add(super::THAI);
        let mut used: Vec<String> = crate::main_window_ui::TEXTS.iter().map(|s| s.to_string()).collect();
        used.extend(phai_ui::text::scan(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")), &["main_window_ui.rs", "web"]));
        assert_eq!(phai_ui::text::problems(&used), Vec::<String>::new());
    }
}
