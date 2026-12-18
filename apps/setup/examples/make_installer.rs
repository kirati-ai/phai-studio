//! Makes Phai Studio's own setup program: `cargo run -p phai-setup --example make_installer
//! --release` after `cargo build --release -p phai-studio -p phai-setup -p phai-webapp`. It packs, onto the
//! setup program, Phai Studio, the setup program again (Publish needs it beside Phai Studio),
//! phai-webapp (Build > Run as App), and phai-ui's source - the library every new project builds with - its Cargo.toml made to stand
//! alone. Out comes `dist/PhaiStudio-<version>-setup.exe`. It carries nothing of Rust: on a computer
//! without cargo the setup installs Rust first, rustup-init fetched from rust-lang.org (its SHA-256
//! checked), for the version Studio is built with (`rustc -V` as this is packed).

use std::path::PathBuf;

#[path = "common/libs.rs"]
mod libs;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let release = root.join("target").join("release");
    let read = |p: PathBuf| std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e} - build it first with --release", p.display()));
    let ws = std::fs::read_to_string(root.join("Cargo.toml")).unwrap_or_default();
    let version = ws
        .lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| l.trim().strip_prefix("version").and_then(|v| v.trim_start().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string()))
        .unwrap_or_else(|| "0.1.0".into());
    let stub = read(release.join("phai-setup.exe"));
    let mut files = vec![("phai-studio.exe".to_string(), read(release.join("phai-studio.exe"))), ("phai-setup.exe".to_string(), stub.clone())];
    // Build > Run as App opens a web app in phai-webapp, beside Phai Studio (docs/webview.md)
    files.push(("phai-webapp.exe".to_string(), read(release.join("phai-webapp.exe"))));
    // the libraries a new project builds with, and every crate they take by path, side by side
    // (common/libs.rs): without one a project made with the installed Studio does not build
    let libs = libs::closure(&root.join("crates"));
    for lib in &libs {
        for (rel, data) in libs::files_of(lib, &libs) {
            files.push((format!("{}/{rel}", lib.name), data));
        }
    }
    // the one Phai License 1.1 (LICENSE is LICENSES/Phai-License-1.1.md); releases up to 0.2.26 carried MIT and PolyForm
    files.push(("LICENSE.txt".into(), std::fs::read(root.join("LICENSE")).expect("LICENSE")));
    // The Thai guide, opened by Help > Phai Studio Guide (F1) from help\ beside the program - its
    // folders too (the Toolbox pages' icons/ and img/).
    fn add_dir(dir: &std::path::Path, under: &str, files: &mut Vec<(String, Vec<u8>)>) {
        let Ok(read) = std::fs::read_dir(dir) else { return };
        for e in read.flatten() {
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            let path = e.path();
            if path.is_dir() {
                add_dir(&path, &format!("{under}/{name}"), files);
            } else if let Ok(data) = std::fs::read(&path) {
                files.push((format!("{under}/{name}"), data));
            }
        }
    }
    add_dir(&root.join("docs").join("help"), "help", &mut files);
    // Phai forms open in Phai Studio with their own icon - .phf, and .phaiform as they were called
    // before 0.2.6.
    files.push(("phf.ico".into(), read(root.join("apps").join("studio").join("phf.ico"))));
    let form = |ext: &str| phai_pack::FileType { ext: ext.into(), prog_id: "PhaiStudio.Form".into(), description: "Phai form".into(), icon: "phf.ico".into() };
    // A project file (.phj) and a workspace (.phw) open in Phai Studio too, each with its icon
    // (apps/studio/art/make_project_icons.py; docs/phaiproject.md).
    files.push(("phj.ico".into(), read(root.join("apps").join("studio").join("phj.ico"))));
    files.push(("phw.ico".into(), read(root.join("apps").join("studio").join("phw.ico"))));
    let project = phai_pack::FileType { ext: "phj".into(), prog_id: "PhaiStudio.Project".into(), description: "Phai Studio project".into(), icon: "phj.ico".into() };
    let workspace = phai_pack::FileType { ext: "phw".into(), prog_id: "PhaiStudio.Workspace".into(), description: "Phai Studio workspace".into(), icon: "phw.ico".into() };
    let _ = std::fs::read(root.join("NOTICE")).map(|l| files.push(("NOTICE.txt".into(), l)));
    let mut m = phai_pack::Manifest { name: "Phai Studio".into(), title: "สตูดิโอไผ่ · Phai Studio".into(), version: version.clone(), publisher: "Monrak Net".into(), exe: "phai-studio.exe".into(), desktop: true, all_users: false, files: vec![], file_types: vec![form("phf"), form("phaiform"), project, workspace], browser: false, opens: Vec::new(), ..Default::default() };
    // the Rust the setup installs first when the computer has none: the one Studio is built with
    m.rust = libs::rust_version();
    let out_dir = root.join("dist");
    std::fs::create_dir_all(&out_dir).expect("dist folder");
    let out = out_dir.join(format!("PhaiStudio-{version}-setup.exe"));
    let packed = phai_pack::pack(&stub, &m, &files);
    std::fs::write(&out, &packed).expect("the setup written");
    println!("{} files, {} KB, Rust {} installed first when missing -> {}", files.len(), packed.len() / 1024, m.rust, out.display());
}

#[cfg(test)]
mod tests {
    /// The libraries packed side by side are whole: a project naming phai-ui (Windows' and Linux's
    /// drawn forms) and phai-data resolves with Cargo, offline, against the packed copies alone.
    #[test]
    fn the_packed_libraries_stand_alone() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let libs = super::libs::closure(&root.join("crates"));
        let names: Vec<&str> = libs.iter().map(|l| l.name.as_str()).collect();
        for n in ["phai-ui", "phai-gzip", "phai-image", "phai-surface", "phai-display", "phai-sql"] {
            assert!(names.contains(&n), "{n} packed: {names:?}");
        }
        // what phai-os's crates read from above themselves comes with them
        let wayland = libs.iter().find(|l| l.name == "phai-wayland").unwrap();
        let files = super::libs::files_of(wayland, &libs);
        assert!(files.iter().any(|f| f.0 == "brought/desktop/protocol/wayland.xml"), "phai-wayland's protocols");
        let build = files.iter().find(|f| f.0 == "build.rs").map(|f| String::from_utf8_lossy(&f.1).to_string()).unwrap();
        assert!(build.contains("\"brought/desktop/protocol\"") && !build.contains("\"../../desktop"), "build.rs names the copy");
        let dir = std::env::temp_dir().join(format!("phai-libs-{} ไผ่", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for lib in &libs {
            let files = super::libs::files_of(lib, &libs);
            // installed alone, a crate has only its own folder: nothing it builds with is read from above it
            let outside = super::libs::reaches_outside(lib, &files);
            assert!(outside.is_empty(), "read from above the packed crate: {outside:#?}");
            for (rel, data) in files {
                assert!(!rel.starts_with("tests/") && !rel.starts_with("fuzz/"), "{}/{rel}", lib.name);
                let at = dir.join(&lib.name).join(&rel);
                std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                std::fs::write(at, data).unwrap();
            }
            let toml = std::fs::read_to_string(dir.join(&lib.name).join("Cargo.toml")).unwrap();
            assert!(!toml.contains("workspace = true") && !toml.contains(".workspace"), "{}: {toml}", lib.name);
        }
        let app = dir.join("app");
        std::fs::create_dir_all(app.join("src")).unwrap();
        std::fs::write(app.join("src").join("main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(app.join("Cargo.toml"), "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nphai-ui = { path = \"../phai-ui\", features = [\"drawn\"] }\nphai-data = { path = \"../phai-data\" }\n").unwrap();
        // the versions this computer has (offline): Studio's own lock
        std::fs::copy(root.join("Cargo.lock"), app.join("Cargo.lock")).unwrap();
        let out = std::process::Command::new(env!("CARGO")).args(["metadata", "--offline", "--format-version", "1"]).current_dir(&app).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
