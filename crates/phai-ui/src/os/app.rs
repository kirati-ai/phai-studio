//! phai-ui's everyday calls on Linux, so a program that uses them builds there: the time now by
//! the computer's own zone, a file or web address opened with what the desktop opens it with,
//! the program's folder, the end of the program.

use std::path::PathBuf;

pub use crate::convert::DateTime;

thread_local! {
    /// What the program put on the clipboard (the desktop's own clipboard comes in a later step).
    static CLIP: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

/// The words on the clipboard. Until phai-app hands the desktop's clipboard to programs, what
/// this program itself put there.
pub fn clipboard_text() -> String {
    CLIP.with(|c| c.borrow().clone())
}

/// Words put on the clipboard (this program's, as [`clipboard_text`] says).
pub fn set_clipboard_text(text: &str) {
    CLIP.with(|c| *c.borrow_mut() = text.to_string());
}

/// A file, folder or web address opened as the desktop opens it (`xdg-open`; on Windows `start`).
pub fn open_with_windows(target: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd").args(["/C", "start", "", target]).spawn();
    #[cfg(not(windows))]
    let r = std::process::Command::new("xdg-open").arg(target).spawn();
    if let Err(e) = r {
        eprintln!("phai-ui-os: cannot open {target}: {e}");
    }
}

/// The folder the program is in.
pub fn app_folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."))
}

/// Ends the program: its window closes ([`crate::os::form::close`] of the main window).
pub fn exit_app() {
    crate::os::form::quit();
}

/// The local date and time now: the clock in UTC moved by the zone the computer is in
/// (`/etc/localtime`, or `TZ` naming a file under /usr/share/zoneinfo); UTC when it has none.
pub fn now() -> DateTime {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs() as i64;
    let local = secs + zone_offset(secs);
    date_time(local, d.subsec_millis())
}

/// `secs` (seconds since 1970 in the zone wanted) as a date and time.
pub fn date_time(secs: i64, millis: u32) -> DateTime {
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400) as u32;
    let (year, month, day) = civil(days);
    DateTime { year, month, day, hour: rest / 3600, minute: rest / 60 % 60, second: rest % 60, millisecond: millis }
}

/// Days since 1970-01-01 as (year, month, day) - the proleptic Gregorian calendar.
fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
    (year, month, day)
}

/// Seconds the computer's zone is ahead of UTC at `secs`.
fn zone_offset(secs: i64) -> i64 {
    let file = match std::env::var("TZ") {
        Ok(tz) if tz.starts_with('/') => PathBuf::from(tz),
        Ok(tz) if !tz.is_empty() && !tz.contains("..") => PathBuf::from("/usr/share/zoneinfo").join(tz.trim_start_matches(':')),
        _ => PathBuf::from("/etc/localtime"),
    };
    std::fs::read(file).ok().and_then(|b| tzif_offset(&b, secs)).unwrap_or(0)
}

/// The offset a TZif file (RFC 8536) gives at `secs`: the last change at or before it, else the
/// first kind of time. Version 2 and later: the 64-bit part; version 1: the 32-bit one.
pub fn tzif_offset(b: &[u8], secs: i64) -> Option<i64> {
    let counts = |at: usize| -> Option<[usize; 6]> {
        if b.get(at..at + 4)? != b"TZif" {
            return None;
        }
        let mut n = [0usize; 6];
        for (k, v) in n.iter_mut().enumerate() {
            let p = at + 20 + 4 * k;
            *v = u32::from_be_bytes(b.get(p..p + 4)?.try_into().ok()?) as usize;
        }
        Some(n) // isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt
    };
    let n1 = counts(0)?;
    let size = |n: [usize; 6], t: usize| n[3] * t + n[3] + n[4] * 6 + n[5] + n[2] * (t + 4) + n[1] + n[0];
    let (at, n, t) = if b[4] >= b'2' {
        let second = 44 + size(n1, 4);
        (second, counts(second)?, 8)
    } else {
        (0, n1, 4)
    };
    let times = at + 44;
    let idx = times + n[3] * t;
    let types = idx + n[3];
    let when = |i: usize| -> Option<i64> {
        let p = times + i * t;
        Some(if t == 8 { i64::from_be_bytes(b.get(p..p + 8)?.try_into().ok()?) } else { i32::from_be_bytes(b.get(p..p + 4)?.try_into().ok()?) as i64 })
    };
    let mut kind = 0usize;
    for i in 0..n[3] {
        if when(i)? > secs {
            break;
        }
        kind = *b.get(idx + i)? as usize;
    }
    let p = types + kind * 6;
    Some(i32::from_be_bytes(b.get(p..p + 4)?.try_into().ok()?) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_from_seconds() {
        let d = date_time(0, 0);
        assert_eq!((d.year, d.month, d.day, d.hour), (1970, 1, 1, 0));
        // 2026-12-08 11:30:15 UTC, and leap day 2024-02-29
        let d = date_time(1_796_729_415, 5);
        assert_eq!((d.year, d.month, d.day, d.hour, d.minute, d.second, d.millisecond), (2026, 12, 8, 11, 30, 15, 5));
        let d = date_time(1_709_164_800, 0);
        assert_eq!((d.year, d.month, d.day), (2024, 2, 29));
        let d = date_time(-1, 0);
        assert_eq!((d.year, d.month, d.day, d.hour, d.minute, d.second), (1969, 12, 31, 23, 59, 59));
    }

    /// A TZif file as a zone writes it: Bangkok (one kind, +7 h) and a zone with a change.
    #[test]
    fn a_zone_file_gives_its_offset() {
        fn tzif(version: u8, changes: &[(i64, u8)], kinds: &[i32]) -> Vec<u8> {
            let head = |t: usize| {
                let mut h = b"TZif".to_vec();
                h.push(version);
                h.extend([0u8; 15]);
                for n in [0, 0, 0, changes.len(), kinds.len(), 4] {
                    h.extend((n as u32).to_be_bytes());
                }
                let mut body = Vec::new();
                for (w, _) in changes {
                    if t == 8 { body.extend(w.to_be_bytes()) } else { body.extend((*w as i32).to_be_bytes()) }
                }
                body.extend(changes.iter().map(|c| c.1));
                for k in kinds {
                    body.extend(k.to_be_bytes());
                    body.extend([0u8, 0]);
                }
                body.extend(b"ABC\0");
                h.extend(body);
                h
            };
            let mut f = head(4);
            if version >= b'2' {
                f.extend(head(8));
                f.extend(b"\n<+07>-7\n");
            }
            f
        }
        let bkk = tzif(b'2', &[], &[25_200]);
        assert_eq!(tzif_offset(&bkk, 1_796_729_415), Some(25_200));
        let changing = tzif(b'2', &[(1_000, 1)], &[3_600, 7_200]);
        assert_eq!(tzif_offset(&changing, 999), Some(3_600));
        assert_eq!(tzif_offset(&changing, 1_000), Some(7_200));
        let old = tzif(0, &[(1_000, 1)], &[3_600, 7_200]);
        assert_eq!(tzif_offset(&old, 5_000), Some(7_200));
        assert_eq!(tzif_offset(b"not a zone", 0), None);
        assert_eq!(tzif_offset(&bkk[..30], 0), None, "cut short: none, not a panic");
    }
}
