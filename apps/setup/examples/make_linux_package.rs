//! Makes Phai Studio's Linux downloads, after `cargo build --release -p phai-studio --target
//! x86_64-unknown-linux-musl` (static, runs on every x86-64 Linux), or `aarch64-unknown-linux-musl`
//! with `-- aarch64` (ARM64):
//!
//! - `dist/phai-studio-<version>-linux-<x86_64|aarch64>.tar.gz`: Phai Studio, its icon, its menu entry and
//!   `install.sh` (apps/setup/linux), which installs Rust first when it is missing (the
//!   distribution's package or rustup), then Studio. Nothing of Rust is carried.
//!
//! rustup installs the Rust Studio is built with (`rustc -V` as this is packed).

use std::path::PathBuf;

#[path = "common/libs.rs"]
mod libs;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let read = |p: PathBuf| std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    let ws = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let version = ws
        .lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| l.trim().strip_prefix("version").and_then(|v| v.trim_start().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string()))
        .unwrap_or_else(|| "0.1.0".into());
    let arch = std::env::args().nth(1).unwrap_or_else(|| "x86_64".into());
    assert!(arch == "x86_64" || arch == "aarch64", "x86_64 or aarch64, not {arch}");
    let host = format!("{arch}-unknown-linux-musl");
    let studio = read(root.join("target").join(&host).join("release").join("phai-studio"));
    assert_eq!(&studio[..4], b"\x7fELF", "a Linux program");
    // e_machine: 62 x86-64, 183 AArch64
    let machine = u16::from_le_bytes([studio[18], studio[19]]);
    assert_eq!(machine, if arch == "aarch64" { 183 } else { 62 }, "built for {arch}");
    let rust = libs::rust_version();
    // the icon: the 256-pixel picture of phai-studio.ico, a PNG already
    let ico = read(root.join("apps").join("studio").join("phai-studio.ico"));
    let png = icon_png(&ico).expect("a PNG frame in phai-studio.ico");
    let linux = root.join("apps").join("setup").join("linux");
    let script = String::from_utf8(read(linux.join("install.sh"))).expect("UTF-8").replace("@RUST_VERSION@", &rust).replace("@STUDIO_VERSION@", &version);
    let top = format!("phai-studio-{version}");
    let f = |name: &str, mode: u32, data: Vec<u8>| phai_pack::tar::Entry { path: format!("{top}/{name}"), mode, data: Some(data) };
    let mut entries = vec![
        phai_pack::tar::Entry { path: top.clone(), mode: 0o755, data: None },
        f("install.sh", 0o755, script.into_bytes()),
        f("phai-studio", 0o755, studio),
        f("phai-studio.png", 0o644, png),
        f("phai-studio.desktop", 0o644, read(linux.join("phai-studio.desktop"))),
        f("NOTICE", 0o644, read(root.join("NOTICE"))),
        f("LICENSE", 0o644, read(root.join("LICENSE"))),
    ];
    // the libraries a new project builds with, beside Studio as on Windows (common/libs.rs); install.sh
    // copies those `libraries` names
    let libs = libs::closure(&root.join("crates"));
    for lib in &libs {
        entries.push(phai_pack::tar::Entry { path: format!("{top}/{}", lib.name), mode: 0o755, data: None });
        let mut dirs: Vec<String> = Vec::new();
        for (rel, data) in libs::files_of(lib, &libs) {
            // each folder before its files
            let mut at = 0;
            while let Some(i) = rel[at..].find('/') {
                let d = rel[..at + i].to_string();
                if !dirs.contains(&d) {
                    entries.push(phai_pack::tar::Entry { path: format!("{top}/{}/{d}", lib.name), mode: 0o755, data: None });
                    dirs.push(d);
                }
                at += i + 1;
            }
            entries.push(f(&format!("{}/{rel}", lib.name), 0o644, data));
        }
    }
    entries.push(f("libraries", 0o644, libs.iter().map(|l| format!("{}\n", l.name)).collect::<String>().into_bytes()));
    let mtime = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let dist = root.join("dist");
    std::fs::create_dir_all(&dist).expect("dist");
    let out = dist.join(format!("phai-studio-{version}-linux-{arch}.tar.gz"));
    let gz = phai_pack::tar::write_gz(&entries, mtime).expect("the archive");
    std::fs::write(&out, &gz).expect("written");
    println!("{} MB, Rust {rust} installed by install.sh -> {}", gz.len() >> 20, out.display());
}

/// The largest PNG picture in an .ico (Windows' icons keep their 256-pixel picture as a PNG).
fn icon_png(ico: &[u8]) -> Option<Vec<u8>> {
    let n = u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?) as usize;
    (0..n)
        .filter_map(|i| {
            let e = ico.get(6 + 16 * i..22 + 16 * i)?;
            let size = u32::from_le_bytes(e[8..12].try_into().ok()?) as usize;
            let at = u32::from_le_bytes(e[12..16].try_into().ok()?) as usize;
            let data = ico.get(at..at + size)?;
            data.starts_with(b"\x89PNG").then(|| data.to_vec())
        })
        .max_by_key(|d| d.len())
}
