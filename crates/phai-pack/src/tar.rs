//! A tar archive (POSIX ustar, IEEE Std 1003.1-2017 "pax" format's ustar header), written from the
//! standard: Phai Studio's Linux download is a `.tar.gz` that any Linux opens with its own `tar`
//! (busybox's included). Folders and files only, each with its permission bits; names up to 255
//! bytes (split into ustar's prefix and name at a `/`), longer ones refused rather than cut.

/// A file or folder in the archive: its path with `/`, its mode (`0o755`), and its bytes (none for
/// a folder).
pub struct Entry {
    pub path: String,
    pub mode: u32,
    pub data: Option<Vec<u8>>,
}

/// ustar's 512-byte header for `path` (split into prefix and name), `mode`, `size`, `kind`
/// (`b'0'` a file, `b'5'` a folder), `mtime`.
fn header(path: &str, mode: u32, size: u64, kind: u8, mtime: u64) -> Result<[u8; 512], String> {
    let mut h = [0u8; 512];
    let bytes = path.as_bytes();
    let (prefix, name) = if bytes.len() <= 100 {
        (&b""[..], bytes)
    } else {
        // the last `/` that leaves a name of at most 100 and a prefix of at most 155
        let cut = (0..bytes.len()).rev().filter(|&i| bytes[i] == b'/').find(|&i| bytes.len() - i - 1 <= 100 && i <= 155 && i > 0).ok_or_else(|| format!("{path}: too long a name for tar"))?;
        (&bytes[..cut], &bytes[cut + 1..])
    };
    if name.is_empty() {
        return Err(format!("{path}: no name"));
    }
    h[..name.len()].copy_from_slice(name);
    let octal = |h: &mut [u8; 512], at: usize, len: usize, v: u64| {
        let s = format!("{:0width$o}", v, width = len - 1);
        h[at..at + len - 1].copy_from_slice(s.as_bytes());
    };
    octal(&mut h, 100, 8, mode as u64 & 0o7777);
    octal(&mut h, 108, 8, 0);
    octal(&mut h, 116, 8, 0);
    if size >= 8u64.pow(11) {
        return Err(format!("{path}: over 8 GB"));
    }
    octal(&mut h, 124, 12, size);
    octal(&mut h, 136, 12, mtime);
    h[156] = kind;
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[265..269].copy_from_slice(b"root");
    h[297..301].copy_from_slice(b"root");
    h[345..345 + prefix.len()].copy_from_slice(prefix);
    // the checksum: the header's bytes summed with its own field as spaces
    h[148..156].fill(b' ');
    let sum: u32 = h.iter().map(|&b| b as u32).sum();
    let s = format!("{sum:06o}\0 ");
    h[148..156].copy_from_slice(s.as_bytes());
    Ok(h)
}

/// The archive of `entries`, in their order, ending with its two empty blocks. A path that climbs
/// out (`..`) or starts at `/` is refused.
pub fn write(entries: &[Entry], mtime: u64) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    for e in entries {
        if e.path.starts_with('/') || e.path.split('/').any(|p| p == "..") {
            return Err(format!("{}: not a path inside the archive", e.path));
        }
        match &e.data {
            None => {
                let p = if e.path.ends_with('/') { e.path.clone() } else { format!("{}/", e.path) };
                out.extend_from_slice(&header(&p, e.mode, 0, b'5', mtime)?);
            }
            Some(d) => {
                out.extend_from_slice(&header(&e.path, e.mode, d.len() as u64, b'0', mtime)?);
                out.extend_from_slice(d);
                out.resize(out.len().div_ceil(512) * 512, 0);
            }
        }
    }
    out.resize(out.len() + 1024, 0);
    Ok(out)
}

/// What [`write`] wrote, read back (for tests and for checking a package): path, mode, bytes.
pub fn read(tar: &[u8]) -> Result<Vec<(String, u32, Option<Vec<u8>>)>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + 512 <= tar.len() {
        let h = &tar[at..at + 512];
        if h.iter().all(|&b| b == 0) {
            break;
        }
        let field = |a: usize, n: usize| String::from_utf8_lossy(&h[a..a + n]).trim_end_matches('\0').to_string();
        let num = |a: usize, n: usize| u64::from_str_radix(field(a, n).trim_matches(|c: char| c == ' ' || c == '\0'), 8).map_err(|e| e.to_string());
        let sum: u32 = h.iter().enumerate().map(|(i, &b)| if (148..156).contains(&i) { b' ' as u32 } else { b as u32 }).sum();
        if num(148, 8)? as u32 != sum {
            return Err(format!("bad checksum at {at}"));
        }
        let (prefix, name) = (field(345, 155), field(0, 100));
        let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
        let mode = num(100, 8)? as u32;
        let size = num(124, 12)? as usize;
        at += 512;
        if h[156] == b'5' {
            out.push((path, mode, None));
        } else {
            let data = tar.get(at..at + size).ok_or("cut short")?.to_vec();
            out.push((path, mode, Some(data)));
            at += size.div_ceil(512) * 512;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archive_comes_back_whole() {
        let long = format!("phai-studio-0.2.27/rust/{}/libstd.rlib", "lib/rustlib/x86_64-unknown-linux-musl/lib/self-contained/".repeat(2));
        let entries = vec![
            Entry { path: "phai-studio-0.2.27".into(), mode: 0o755, data: None },
            Entry { path: "phai-studio-0.2.27/install.sh".into(), mode: 0o755, data: Some(b"#!/bin/sh\necho ok\n".to_vec()) },
            Entry { path: "phai-studio-0.2.27/สตูดิโอไผ่.desktop".into(), mode: 0o644, data: Some("Name=สตูดิโอไผ่".as_bytes().to_vec()) },
            Entry { path: long.clone(), mode: 0o644, data: Some(vec![7u8; 1500]) },
            Entry { path: "empty".into(), mode: 0o644, data: Some(Vec::new()) },
        ];
        assert!(long.len() > 100);
        let tar = write(&entries, 1_700_000_000).unwrap();
        assert_eq!(tar.len() % 512, 0);
        let back = read(&tar).unwrap();
        assert_eq!(back.len(), 5);
        assert_eq!(back[0], ("phai-studio-0.2.27/".to_string(), 0o755, None));
        assert_eq!(back[1].1, 0o755);
        assert_eq!(back[2].0, "phai-studio-0.2.27/สตูดิโอไผ่.desktop");
        assert_eq!(back[3].0, long, "a long name split at a / into prefix and name");
        assert_eq!(back[3].2.as_ref().unwrap().len(), 1500);
        assert_eq!(back[4].2.as_deref(), Some(&[][..]));
    }

    #[test]
    fn what_tar_cannot_hold_is_refused() {
        let e = |p: &str| vec![Entry { path: p.into(), mode: 0o644, data: Some(vec![]) }];
        assert!(write(&e(&"a".repeat(101)), 0).is_err(), "no / to split at");
        assert!(write(&e(&format!("{}/{}", "a".repeat(160), "b")), 0).is_err(), "prefix over 155");
        assert!(write(&e("../x"), 0).is_err());
        assert!(write(&e("/etc/x"), 0).is_err());
    }
}

/// [`write`], then gzip (RFC 1952, Phai's own deflate): a `.tar.gz` any `tar -xzf` opens.
pub fn write_gz(entries: &[Entry], mtime: u64) -> Result<Vec<u8>, String> {
    Ok(phai_gzip::gzip(&write(entries, mtime)?))
}
