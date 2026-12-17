//! Rust for Phai Studio's Windows setup: Rust is installed first when the computer has no cargo, by
//! Rust's own installer (rustup-init) fetched from rust-lang.org while the setup runs, its SHA-256
//! checked; nothing of Rust is carried by the setup. Rust's Windows toolchain needs Microsoft's linker,
//! which only Microsoft hands out: the setup looks for it and offers Microsoft's Build Tools installer.

use std::path::{Path, PathBuf};

/// rustup-init for 64-bit Windows, from rust-lang.org (its SHA-256 beside it, at the same address
/// with `.sha256`).
pub const RUSTUP_INIT_URL: &str = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe";

/// rustup-init's words for a Rust as small as builds Studio's projects: no questions, the minimal
/// profile (rustc, cargo, the standard library), `version` made the default.
pub fn rustup_init_args(version: &str) -> Vec<String> {
    ["-y", "--profile", "minimal", "--default-toolchain", version].iter().map(|s| s.to_string()).collect()
}

/// The SHA-256 a `.sha256` file of rust-lang.org says (`<64 hex digits>  rustup-init.exe`), small letters.
pub fn sha256_said(file: &str) -> Option<String> {
    let word = file.split_whitespace().next()?;
    (word.len() == 64 && word.chars().all(|c| c.is_ascii_hexdigit())).then(|| word.to_ascii_lowercase())
}

// --- Microsoft's linker (Rust's Windows toolchain, x86_64-pc-windows-msvc) -----------------------

/// Where Microsoft's installer keeps vswhere, the program that says which Visual Studio (or Build
/// Tools) is installed: `%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe`.
pub fn vswhere_path(program_files_x86: &Path) -> PathBuf {
    program_files_x86.join("Microsoft Visual Studio").join("Installer").join("vswhere.exe")
}

/// vswhere's words that ask for an installation with the C++ compiler and linker for x64, Build
/// Tools included: it answers with the installation's folder, or nothing.
pub fn vswhere_args() -> Vec<&'static str> {
    vec!["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"]
}

/// Microsoft's linker for x64 in the usual places, when vswhere is not there or says nothing:
/// `<Program Files>\Microsoft Visual Studio\<year>\<edition>\VC\Tools\MSVC\<version>\bin\Hostx64\x64\link.exe`.
pub fn known_linkers(program_files: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let dirs = |p: &Path| -> Vec<PathBuf> { std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default() };
    for pf in program_files {
        for year in dirs(&pf.join("Microsoft Visual Studio")) {
            for edition in dirs(&year) {
                for version in dirs(&edition.join("VC").join("Tools").join("MSVC")) {
                    let link = version.join("bin").join("Hostx64").join("x64").join("link.exe");
                    if link.is_file() {
                        out.push(link);
                    }
                }
            }
        }
    }
    out
}

/// Whether an installation folder vswhere named has the linker (`VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe`).
pub fn installation_has_linker(installation: &Path) -> bool {
    let tools = installation.join("VC").join("Tools").join("MSVC");
    std::fs::read_dir(tools).map(|r| r.flatten().any(|e| e.path().join("bin").join("Hostx64").join("x64").join("link.exe").is_file())).unwrap_or(false)
}

/// Microsoft's own address for its Build Tools installer (Visual Studio 2022): fetched on the
/// person's computer when they choose to, never carried by Phai's setup.
pub const BUILD_TOOLS_URL: &str = "https://aka.ms/vs/17/release/vs_BuildTools.exe";

/// The Build Tools installer's words for only what Rust needs: the C++ compiler and linker for x64
/// and the Windows SDK (its libraries), shown as it goes, waited for, no restart - as Rust's own
/// installer asks for them.
pub fn build_tools_args() -> Vec<&'static str> {
    vec![
        "--passive",
        "--wait",
        "--norestart",
        "--add",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "--add",
        "Microsoft.VisualStudio.Component.Windows11SDK.22621",
    ]
}

/// What the setup offers, from what is on the computer: install Rust first (ticked when there is no
/// cargo), and Microsoft's Build Tools (shown and ticked when the linker is missing).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    /// The box "Install Rust" is ticked.
    pub rust: bool,
    /// The box for Microsoft's Build Tools is ticked (and shown).
    pub build_tools: bool,
}

/// [`Offer`] for a computer that has cargo or not and Microsoft's linker or not.
pub fn offer(has_rust: bool, has_linker: bool) -> Offer {
    Offer { rust: !has_rust, build_tools: !has_linker }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setup_offers_what_is_missing() {
        assert_eq!(offer(false, false), Offer { rust: true, build_tools: true });
        assert_eq!(offer(true, true), Offer { rust: false, build_tools: false }, "cargo there: the Rust step skipped");
        assert_eq!(offer(true, false), Offer { rust: false, build_tools: true });
    }

    #[test]
    fn rust_and_build_tools_command_lines() {
        assert_eq!(rustup_init_args("1.100.0").join(" "), "-y --profile minimal --default-toolchain 1.100.0");
        assert!(RUSTUP_INIT_URL.starts_with("https://static.rust-lang.org/"));
        assert_eq!(vswhere_args().join(" "), "-latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath");
        let a = build_tools_args().join(" ");
        assert!(a.contains("--add Microsoft.VisualStudio.Component.VC.Tools.x86.x64") && a.contains("Windows11SDK") && a.contains("--wait"));
        assert!(!a.contains("--quiet"), "passive: the person sees Microsoft's installer at work");
        assert!(BUILD_TOOLS_URL.starts_with("https://aka.ms/"));
        assert!(vswhere_path(Path::new("C:/PF86")).ends_with("Microsoft Visual Studio/Installer/vswhere.exe"));
    }

    #[test]
    fn the_sha256_beside_rustup_init_is_read() {
        let h = "a".repeat(64);
        assert_eq!(sha256_said(&format!("{}  rustup-init.exe\n", h.to_uppercase())).as_deref(), Some(h.as_str()));
        assert_eq!(sha256_said("<html>not found</html>"), None);
        assert_eq!(sha256_said(""), None);
    }

    #[test]
    fn linkers_are_found_where_visual_studio_puts_them() {
        let tmp = std::env::temp_dir().join(format!("phai-pack-msvc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(known_linkers(std::slice::from_ref(&tmp)).is_empty());
        let install = tmp.join("Microsoft Visual Studio").join("2022").join("BuildTools");
        let bin = install.join("VC").join("Tools").join("MSVC").join("14.44.35207").join("bin").join("Hostx64").join("x64");
        assert!(!installation_has_linker(&install));
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("link.exe"), b"").unwrap();
        assert_eq!(known_linkers(std::slice::from_ref(&tmp)), vec![bin.join("link.exe")]);
        assert!(installation_has_linker(&install));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
