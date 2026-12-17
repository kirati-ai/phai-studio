//! About: Help > About - Phai Studio's icon, name and version; links to its website, its license
//! terms, its source and its issues; who makes it; the tools it works with and their versions (Rust,
//! Cargo, rust-analyzer, Git, the system) - found in the background, copied in one click for a
//! problem report - and a button that looks for a newer Phai Studio.
//!
//! The window is about.phf (about_ui.rs on Windows, os/about_ui.rs on Linux, both written by Studio);
//! here is what it does, the same on both systems.
//!
//! What if: a tool is not on this computer ("not found"), or hangs (its own thread: the window opens
//! and closes meanwhile, its answer then dropped); the window is closed before the versions come (the
//! thread's answer goes nowhere, nothing kept); `PHAI_ASK_SHOT=FILE.png` (Windows): photographed once
//! the versions are in, then closed.

#![allow(unused_variables, unused_imports)] // an event's method need not use all it is given (ui, e), nor the file all the prelude brings

use crate::about_ui::{AboutEvents, AboutUi};
use crate::host::Quiet;
use phai_ui::prelude::*;
use phai_ui::text::{t, tf};
use std::path::Path;
use std::sync::{Arc, Mutex};

const REPO: &str = env!("CARGO_PKG_REPOSITORY");

/// Phai Studio's icon, drawn at the window's top left.
const ICON: &[u8] = include_bytes!("../phai-studio.ico");

/// Where the links on the right go, in their order: the website, the license, the source, the issues.
pub fn link_targets() -> [String; 4] {
    [crate::SITE.to_string(), format!("{REPO}/blob/main/LICENSE"), REPO.to_string(), format!("{REPO}/issues")]
}

#[derive(Default)]
pub struct About {
    /// Name and version of each tool, as the list shows them.
    rows: Vec<(String, String)>,
    /// The versions, handed over by their thread when it is done.
    found: Arc<Mutex<Option<Vec<(String, String)>>>>,
    /// Check for updates was pressed: the IDE looks once the window has closed.
    pub updates: bool,
}

impl About {
    fn fill(&self, ui: &AboutUi) {
        ui.tools.items_clear();
        for (n, v) in &self.rows {
            ui.tools.items_add(&[n, v]);
        }
    }

    fn open(&self, i: usize) {
        crate::host::open(&link_targets()[i]);
    }
}

impl AboutEvents for About {
    fn loaded(&mut self, ui: &AboutUi) {
        ui.icon.set_image(ICON);
        // the website's own name, the same in every language
        ui.site.set_link_text(crate::SITE.trim_start_matches("https://"));
        ui.version.set_text(&tf("Version {0}", &[&env!("CARGO_PKG_VERSION")]));
        // the licence and the signature from the one place every Phai program reads (phai_ui::license)
        ui.license_words.set_text(phai_ui::license::NAME);
        ui.who.set_text(phai_ui::license::COPYRIGHT);
        self.rows = tool_names().iter().map(|n| (n.to_string(), "...".to_string())).collect();
        self.fill(ui);
        // The versions: each asks a program, so not on the window's thread.
        let found = self.found.clone();
        std::thread::spawn(move || {
            let v = versions();
            if let Ok(mut f) = found.lock() {
                *f = Some(v);
            }
        });
        ui.pump.start();
        ui.ok.focus();
    }

    fn pump_ticked(&mut self, ui: &AboutUi) {
        let Some(v) = self.found.lock().ok().and_then(|mut f| f.take()) else { return };
        ui.pump.stop();
        self.rows = v;
        self.fill(ui);
        // `PHAI_ASK_SHOT=<file.png>`: photographed once the versions are in, then closed.
        #[cfg(windows)]
        if let Some(to) = std::env::var_os("PHAI_ASK_SHOT") {
            let _ = phai_ui::shot::save(ui.hwnd, Path::new(&to));
            ui.close();
        }
    }

    fn site_clicked(&mut self, ui: &AboutUi) {
        self.open(0);
    }

    fn license_clicked(&mut self, ui: &AboutUi) {
        // the whole text, from the one place; its page on the web when it cannot be written here
        if !phai_ui::license::open() {
            self.open(1);
        }
    }

    fn source_clicked(&mut self, ui: &AboutUi) {
        self.open(2);
    }

    fn issues_clicked(&mut self, ui: &AboutUi) {
        self.open(3);
    }

    fn copy_clicked(&mut self, ui: &AboutUi) {
        crate::host::set_clipboard_text(&info_text(&self.rows));
    }

    fn updates_clicked(&mut self, ui: &AboutUi) {
        self.updates = true;
        ui.close();
    }

    fn closed(&mut self, ui: &AboutUi) {
        ui.pump.stop();
    }
}

/// The tools the list names, in its order.
fn tool_names() -> [&'static str; 6] {
    ["Phai Studio", t("phai-ui (in your programs)"), t("Rust compiler"), "Cargo", "rust-analyzer", "Git"]
}

/// Each tool's version, as its program says it - "not found" when it is not on this computer - and
/// the system's last.
fn versions() -> Vec<(String, String)> {
    let cargo = crate::cargo::find_cargo();
    let rustc = cargo.as_ref().map(|c| c.with_file_name(crate::cargo::exe_name("rustc"))).filter(|p| p.is_file());
    let ask = |exe: Option<&Path>, arg: &str| -> String {
        exe.and_then(|e| std::process::Command::new(e).arg(arg).quiet().output().ok())
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| t("not found").to_string())
    };
    #[cfg(windows)]
    let analyzer = phai_editor::lsp::find_server();
    #[cfg(not(windows))]
    let analyzer = Some(std::path::PathBuf::from("rust-analyzer"));
    let ours = env!("CARGO_PKG_VERSION").to_string();
    let names = tool_names();
    let git = crate::cargo::exe_name("git");
    let mut out = vec![
        (names[0].to_string(), ours.clone()),
        (names[1].to_string(), ours),
        (names[2].to_string(), ask(rustc.as_deref(), "-V")),
        (names[3].to_string(), ask(cargo.as_deref(), "-V")),
        (names[4].to_string(), ask(analyzer.as_deref(), "--version")),
        (names[5].to_string(), ask(Some(Path::new(&git)), "--version")),
    ];
    out.push(system_version());
    out
}

/// Windows as Settings > System > About names it: "Windows 11 Home 24H2 (build 26100.2605)".
#[cfg(windows)]
fn system_version() -> (String, String) {
    use phai_ui::win;
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry as reg;
    let get = |name: &str| -> Option<String> {
        let key = win::wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let value = win::wide(name);
        let mut buf = [0u16; 256];
        let mut size = (buf.len() * 2) as u32;
        let mut kind = reg::REG_VALUE_TYPE(0);
        let ok = unsafe { reg::RegGetValueW(reg::HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(value.as_ptr()), reg::RRF_RT_REG_SZ | reg::RRF_RT_REG_DWORD, Some(&mut kind), Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) };
        if ok.is_err() {
            return None;
        }
        if kind == reg::REG_DWORD {
            return Some(u32::from_le_bytes([buf[0] as u8, (buf[0] >> 8) as u8, buf[1] as u8, (buf[1] >> 8) as u8]).to_string());
        }
        Some(String::from_utf16_lossy(&buf[..(size as usize / 2)]).trim_end_matches('\0').to_string())
    };
    let build = get("CurrentBuild").unwrap_or_default();
    // Windows 11 still says "Windows 10" here: its builds start at 22000.
    let mut product = get("ProductName").unwrap_or_else(|| "Windows".into());
    if build.parse::<u32>().is_ok_and(|b| b >= 22000) {
        product = product.replace("Windows 10", "Windows 11");
    }
    let release = get("DisplayVersion").unwrap_or_default();
    let ubr = get("UBR").map(|u| format!(".{u}")).unwrap_or_default();
    ("Windows".to_string(), format!("{product} {release} (build {build}{ubr})").replace("  ", " "))
}

/// Linux as its os-release names it, and the kernel's version: "Alpine Linux v3.21 (kernel 6.12.1)".
#[cfg(not(windows))]
fn system_version() -> (String, String) {
    let release = std::fs::read_to_string("/etc/os-release").or_else(|_| std::fs::read_to_string("/usr/lib/os-release")).unwrap_or_default();
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    ("Linux".to_string(), linux_named(&release, kernel.trim()))
}

/// What os-release's `PRETTY_NAME` (or `NAME`) says, with the kernel's version after it.
#[cfg_attr(windows, allow(dead_code))]
fn linux_named(os_release: &str, kernel: &str) -> String {
    let field = |k: &str| os_release.lines().find_map(|l| l.strip_prefix(k).and_then(|v| v.strip_prefix('='))).map(|v| v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty());
    let name = field("PRETTY_NAME").or_else(|| field("NAME")).unwrap_or_else(|| "Linux".to_string());
    if kernel.is_empty() { name } else { format!("{name} (kernel {kernel})") }
}

/// Everything About says, as text for a problem report.
fn info_text(rows: &[(String, String)]) -> String {
    rows.iter().map(|(n, v)| format!("{n}: {v}")).collect::<Vec<_>>().join("\r\n") + "\r\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_info_copied_is_one_line_a_tool() {
        let rows = vec![("Phai Studio".to_string(), "0.2.8".to_string()), ("Cargo".to_string(), "cargo 1.90.0".to_string())];
        assert_eq!(info_text(&rows), "Phai Studio: 0.2.8\r\nCargo: cargo 1.90.0\r\n");
    }

    #[cfg(windows)]
    #[test]
    fn windows_is_named_with_its_build() {
        let (name, v) = system_version();
        assert_eq!(name, "Windows");
        assert!(v.starts_with("Windows"), "{v}");
        assert!(v.contains("(build "), "{v}");
    }

    #[test]
    fn linux_is_named_by_its_os_release() {
        let alpine = "NAME=\"Alpine Linux\"\nID=alpine\nPRETTY_NAME=\"Alpine Linux v3.21\"\n";
        assert_eq!(linux_named(alpine, "6.12.1-0-lts"), "Alpine Linux v3.21 (kernel 6.12.1-0-lts)");
        assert_eq!(linux_named("NAME=Phai OS\n", ""), "Phai OS");
        assert_eq!(linux_named("", "6.1"), "Linux (kernel 6.1)", "no os-release: Linux still");
    }

    #[test]
    fn the_icon_is_a_picture() {
        let img = phai_image::decode(ICON).expect("phai-studio.ico reads");
        assert!(img.width >= 48 && img.height >= 48, "{}x{}", img.width, img.height);
    }

    #[test]
    fn the_links_go_to_the_site_and_the_repository() {
        let l = link_targets();
        assert_eq!(l[0], crate::SITE);
        assert!(l[1].ends_with("/blob/main/LICENSE") && l[3].ends_with("/issues"), "{l:?}");
    }
}
