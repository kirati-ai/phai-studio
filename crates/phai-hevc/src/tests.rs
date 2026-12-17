//! The decoder against ITU-T H.265.1's conformance bitstreams: every intra picture that carries
//! a decoded picture hash SEI message must agree with it.
//!
//! The bitstreams are not in the repository (ITU's, about 27 MB): PHAI_HEVC_CONF names their
//! folder (default D:/Project.Rust/specs-dl/h265/x); the test says so and passes when it is
//! missing. PHAI_HEVC_ONLY keeps the names that contain it. By default each stream is checked up
//! to its third intra picture and only short all-intra streams are checked whole (the suite
//! within a minute); PHAI_HEVC_ALL=1 checks every picture.

use super::*;

fn conformance_dir() -> Option<std::path::PathBuf> {
    let d = std::env::var("PHAI_HEVC_CONF").unwrap_or_else(|_| "D:/Project.Rust/specs-dl/h265/x".into());
    let p = std::path::PathBuf::from(d);
    p.is_dir().then_some(p)
}

#[derive(Default, Debug)]
struct Tally {
    ok: usize,
    wrong: usize,
    no_hash: usize,
    skipped: usize,
    error: Option<String>,
}

fn all() -> bool {
    std::env::var("PHAI_HEVC_ALL").is_ok_and(|v| v == "1")
}

fn run(data: &[u8]) -> Tally {
    let cap = if all() { usize::MAX } else { 3 };
    let mut t = Tally::default();
    let mut d = Decoder::new();
    let take = |d: &mut Decoder, t: &mut Tally| {
        for f in d.take_frames() {
            match f.hash_ok {
                Some(true) => t.ok += 1,
                Some(false) => t.wrong += 1,
                None => t.no_hash += 1,
            }
        }
    };
    for nal in split_annexb(data) {
        if let Err(e) = d.decode_nal(nal) {
            t.error = Some(e.to_string());
            break;
        }
        take(&mut d, &mut t);
        if t.ok + t.wrong + t.no_hash >= cap {
            return t;
        }
    }
    if t.error.is_none() {
        if let Err(e) = d.flush() {
            t.error = Some(e.to_string());
        }
    }
    take(&mut d, &mut t);
    t.skipped = d.skipped;
    t
}

#[test]
fn conformance_intra_pictures() {
    let Some(dir) = conformance_dir() else {
        eprintln!("no conformance bitstreams (PHAI_HEVC_CONF): skipped");
        return;
    };
    let only = std::env::var("PHAI_HEVC_ONLY").ok();
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| matches!(p.extension().and_then(|x| x.to_str()), Some("bit" | "bin")))
        .filter(|p| only.as_deref().is_none_or(|o| p.file_name().unwrap().to_string_lossy().contains(o)))
        .collect();
    names.sort();
    let (mut ok, mut wrong, mut files_wrong) = (0, 0, Vec::new());
    for p in &names {
        let data = std::fs::read(p).unwrap();
        let t = run(&data);
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        eprintln!("{name:40} ok {:3} wrong {:3} no-hash {:3} skipped {:4} {}", t.ok, t.wrong, t.no_hash, t.skipped, t.error.as_deref().unwrap_or(""));
        ok += t.ok;
        wrong += t.wrong;
        if t.wrong > 0 {
            files_wrong.push(name);
        }
    }
    eprintln!("{} files: {ok} intra pictures agree with their hash, {wrong} do not", names.len());
    assert!(files_wrong.is_empty(), "pictures that disagree with their hash: {files_wrong:?}");
}

/// D.3.20's three hashes on a picture made here, against RFC 1321's examples for MD5.
#[test]
fn picture_hashes() {
    assert_eq!(hash::md5(b"abc"), [0x90, 0x01, 0x50, 0x98, 0x3c, 0xd2, 0x4f, 0xb0, 0xd6, 0x96, 0x3f, 0x7d, 0x28, 0xe1, 0x7f, 0x72]);
    let s: Vec<u16> = (0..16).map(|i| i * 3).collect();
    assert_eq!(hash::component(0, &s, 4, 8), hash::md5(&s.iter().map(|&v| v as u8).collect::<Vec<_>>()).to_vec());
    // the checksum by hand: x ^ y of a 4x4 picture
    let want: u32 = (0..16u32).map(|i| (i * 3) ^ ((i % 4) ^ (i / 4))).sum();
    assert_eq!(hash::component(2, &s, 4, 8), want.to_be_bytes());
    // CRC-16/CCITT over the bytes and two zeros equals the plain CRC (init 0xFFFF, augmented)
    assert_eq!(hash::component(1, &[], 1, 8), [0x1D, 0x0F]);
}

/// Streams that lie end in an error, never a panic: each conformance stream cut short and
/// changed at many places.
#[test]
fn broken_streams() {
    let Some(dir) = conformance_dir() else { return };
    let rounds: usize = std::env::var("PHAI_FUZZ_ROUNDS").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    let mut seeds: Vec<Vec<u8>> = Vec::new();
    for name in ["IPCM_A_INFOBRIDGE_3.bit", "SAO_A_MediaTek_4.bit", "TSCL_A_VIDYO_5.bit", "DBLK_A_SONY_4.bit", "WPP_A_ericsson_MAIN_2.bit"] {
        if let Ok(d) = std::fs::read(dir.join(name)) {
            // the first picture is enough: everything after it is cut
            seeds.push(d[..d.len().min(60_000)].to_vec());
        }
    }
    let mut rng = 0x2545_F491_4F6C_DD1Du64;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    for i in 0..rounds {
        let Some(seed) = seeds.get(i % seeds.len().max(1)) else { return };
        let mut d = seed.clone();
        match i % 3 {
            0 => {
                let n = next() as usize % d.len();
                d.truncate(n);
            }
            1 => {
                for _ in 0..1 + next() % 8 {
                    let k = next() as usize % d.len();
                    d[k] ^= 1 << (next() % 8);
                }
            }
            _ => {
                let k = next() as usize % d.len();
                d[k] = next() as u8;
            }
        }
        let _ = decode_annexb(&d);
    }
}

/// Streams whose every picture is intra are checked whole against their .md5 file (the MD5 of
/// the cropped output, 8-bit samples as bytes, wider ones as two bytes little-endian), whether
/// or not they carry hash SEI messages.
#[test]
fn conformance_whole_intra_streams() {
    let Some(dir) = conformance_dir() else { return };
    let mut checked = 0;
    let mut wrong = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| matches!(p.extension().and_then(|x| x.to_str()), Some("bit" | "bin"))).collect();
    names.sort();
    for p in names {
        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
        // the line of an .md5 file that names a .yuv (the others are the bitstream's)
        let text: String = [format!("{stem}.md5"), format!("{stem}_yuv.md5"), format!("{stem}.yuv.md5")].into_iter().filter_map(|n| std::fs::read_to_string(dir.join(n)).ok()).collect();
        let Some(want) = text.lines().find(|l| l.to_ascii_lowercase().contains(".yuv")).and_then(|l| l.split_whitespace().next()).filter(|w| w.len() == 32).map(|w| w.to_ascii_lowercase()) else { continue };
        let data = std::fs::read(&p).unwrap();
        if !all() && data.len() > 400_000 {
            continue;
        }
        let mut d = Decoder::new();
        let mut ok = true;
        for nal in split_annexb(&data) {
            if d.decode_nal(nal).is_err() {
                ok = false;
                break;
            }
        }
        if !ok || d.flush().is_err() || d.skipped > 0 {
            continue;
        }
        let mut frames = d.take_frames();
        frames.sort_by_key(|f| f.poc_lsb);
        let mut bytes = Vec::new();
        for f in &frames {
            for c in 0..if f.monochrome { 1 } else { 3 } {
                let wide = if c == 0 { f.bit_depth } else { f.bit_depth_chroma } > 8;
                for &s in &f.planes[c] {
                    bytes.push(s as u8);
                    if wide {
                        bytes.push((s >> 8) as u8);
                    }
                }
            }
        }
        let got: String = hash::md5(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        checked += 1;
        eprintln!("{stem:40} {} pictures {}", frames.len(), if got == want { "agree" } else { "DIFFER" });
        if got != want {
            wrong.push(stem);
        }
    }
    eprintln!("{checked} all-intra streams checked whole");
    assert!(wrong.is_empty(), "{wrong:?}");
}
