//! A Windows-forms project made ready for Linux (Build > Platform: Linux; docs/linux-plan.md):
//! each form's `src/os/<form>_ui.rs` written (phai-form's `os`), and once, Cargo.toml taking
//! phai-ui-os as `phai-ui` on Linux and main.rs calling it so. The program's own code is not
//! touched: the same `<Form>Ui` and `<Form>Events` on both.

use std::path::{Path, PathBuf};

use crate::web::{attributes_above, before_first_mod, move_dependencies, NATIVE};

const WINDOWS: &str = "[target.'cfg(windows)'.dependencies]";
const LINUX: &str = "[target.'cfg(target_os = \"linux\")'.dependencies]";

/// What main.rs says on Linux: phai-ui-os is `phai_ui` there, for every file of the program.
const AS_PHAI_UI: &str = "#[cfg(target_os = \"linux\")]\nextern crate phai_ui_os as phai_ui;\n";

/// Where phai-ui-os is: beside Studio when installed, else in this repository.
pub fn phai_ui_os_path() -> PathBuf {
    if let Some(installed) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("phai-ui-os"))).filter(|d| d.join("Cargo.toml").is_file()) {
        return installed;
    }
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("crates").join("phai-ui-os");
    here.canonicalize().map(|p| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\"))).unwrap_or(here)
}

/// The project's Cargo.toml taking phai-ui-os on Linux: phai-ui and windows moved to Windows'
/// own dependencies (from the web's "not the web" table too, which Linux is not either). Once is
/// enough; a second time changes nothing.
pub fn os_cargo_toml(text: &str, dep: &str) -> String {
    if text.contains("phai-ui-os") {
        return text.to_string();
    }
    if text.contains(NATIVE) {
        // built for the web before: phai-ui is in the table for all but the web
        let mut s = text.replace(NATIVE, WINDOWS).trim_end().to_string();
        s.push_str(&format!("\n\n{LINUX}\nphai-ui-os = {dep}\n"));
        return s;
    }
    move_dependencies(text, &["phai-ui", "windows"], WINDOWS, &[LINUX.to_string(), format!("phai-ui-os = {dep}")])
}

/// main.rs with phai-ui-os called `phai_ui` on Linux and each form's `_ui` module taken from
/// `src/os/` there.
pub fn os_main_rs(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let first = if text.contains("extern crate phai_ui_os") { None } else { before_first_mod(&lines) };
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        if Some(i) == first {
            out.push_str(AS_PHAI_UI);
            out.push('\n');
        }
        if let Some(m) = l.trim().strip_prefix("mod ").and_then(|r| r.strip_suffix(';')) {
            if m.ends_with("_ui") && !attributes_above(&lines, i).contains("target_os") {
                out.push_str(&format!("#[cfg_attr(target_os = \"linux\", path = \"os/{m}.rs\")]\n"));
            }
        }
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// Makes `project` ready for Linux: every Windows form's `src/os/<form>_ui.rs` written again
/// (as the form says now), Cargo.toml and main.rs once. Gives what is not on Linux yet
/// (`Form: control (kind)`) and whether Cargo.toml or main.rs changed.
pub fn prepare(project: &Path) -> Result<(Vec<String>, bool), String> {
    let src = project.join("src");
    let windows: Vec<_> = crate::web::forms(&src).into_iter().filter(|(_, f)| !phai_form::surface::is_phai(f)).collect();
    if windows.is_empty() {
        return Ok((Vec::new(), false));
    }
    std::fs::create_dir_all(src.join("os")).map_err(|e| e.to_string())?;
    let mut left_out = Vec::new();
    for (path, f) in &windows {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let file = src.join("os").join(format!("{stem}_ui.rs"));
        let code = phai_form::os::generate(f);
        if std::fs::read_to_string(&file).ok().as_deref() != Some(code.as_str()) {
            std::fs::write(&file, code).map_err(|e| e.to_string())?;
        }
        left_out.extend(phai_form::os::left_out(f).into_iter().map(|x| format!("{}: {x}", f.form.name)));
    }
    let mut changed = false;
    let toml_path = project.join("Cargo.toml");
    let toml = std::fs::read_to_string(&toml_path).map_err(|e| e.to_string())?;
    let new_toml = os_cargo_toml(&toml, &crate::project::library_dependency(&phai_ui_os_path()));
    if new_toml != toml {
        std::fs::write(&toml_path, new_toml).map_err(|e| e.to_string())?;
        changed = true;
    }
    let main_path = src.join("main.rs");
    if let Ok(main) = std::fs::read_to_string(&main_path) {
        let new_main = os_main_rs(&main);
        if new_main != main {
            std::fs::write(&main_path, new_main).map_err(|e| e.to_string())?;
            changed = true;
        }
    }
    Ok((left_out, changed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = "[package]\nname = \"shop\"\n\n[dependencies]\nphai-ui = { path = \"../phai-ui\" }\nwindows = { version = \"0.62\", features = [\n    \"Win32_Foundation\",\n] }\nregex = \"1\"\n\n[profile.release]\nlto = true\n";

    #[test]
    fn cargo_toml_takes_phai_ui_os_on_linux() {
        let t = os_cargo_toml(TOML, "{ path = \"os\" }");
        assert!(t.contains("[target.'cfg(windows)'.dependencies]\nphai-ui = { path = \"../phai-ui\" }\nwindows = { version = \"0.62\", features = [\n    \"Win32_Foundation\",\n] }\n"));
        assert!(t.contains("[target.'cfg(target_os = \"linux\")'.dependencies]\nphai-ui-os = { path = \"os\" }"));
        assert!(t.contains("[dependencies]\nregex = \"1\""), "the rest stay");
        assert!(t.find("[profile.release]") > t.find("phai-ui-os"), "before the next table");
        assert_eq!(os_cargo_toml(&t, "x"), t, "once");
        // the checker in Build no longer sees phai-ui for Linux
        assert_eq!(crate::cargo::windows_only_in(&t), None);
        // after the web: Windows' table is the web's "not the web" one, now Windows' alone
        let web = crate::web::web_cargo_toml(TOML, "{ path = \"web\" }");
        let both = os_cargo_toml(&web, "{ path = \"os\" }");
        assert!(!both.contains("not(target_arch"), "{both}");
        assert!(both.contains("[target.'cfg(windows)'.dependencies]\nphai-ui") && both.contains("phai-web = ") && both.contains("phai-ui-os = "));
        assert_eq!(crate::cargo::windows_only_in(&both), None);
        // and the web after Linux keeps both
        let then_web = crate::web::web_cargo_toml(&os_cargo_toml(TOML, "{ path = \"os\" }"), "{ path = \"web\" }");
        assert!(then_web.contains("phai-ui-os") && then_web.contains("phai-web") && then_web.contains("[target.'cfg(windows)'.dependencies]\nphai-ui"));
        // phai-ui from the workspace
        let ws = os_cargo_toml("[dependencies]\nphai-ui.workspace = true\n", "x");
        assert!(ws.contains("[target.'cfg(windows)'.dependencies]\nphai-ui.workspace = true"), "{ws}");
    }

    #[test]
    fn main_rs_calls_phai_ui_os_phai_ui_on_linux() {
        let main = "#![windows_subsystem = \"windows\"]\n\nmod main_window;\nmod main_window_ui;\nmod text;\n\nfn main() {}\n";
        let m = os_main_rs(main);
        assert!(m.contains("#[cfg(target_os = \"linux\")]\nextern crate phai_ui_os as phai_ui;\n\nmod main_window;\n"));
        assert!(m.contains("#[cfg_attr(target_os = \"linux\", path = \"os/main_window_ui.rs\")]\nmod main_window_ui;"));
        assert_eq!(os_main_rs(&m), m, "once");
        // the web's lines and Linux's together, in either order, each once
        let web_then_os = os_main_rs(&crate::web::web_main_rs(main));
        let os_then_web = crate::web::web_main_rs(&os_main_rs(main));
        for m in [&web_then_os, &os_then_web] {
            assert_eq!(m.matches("path = \"web/main_window_ui.rs\"").count(), 1, "{m}");
            assert_eq!(m.matches("path = \"os/main_window_ui.rs\"").count(), 1, "{m}");
            assert_eq!(m.matches("extern crate").count(), 2, "{m}");
            // an extern crate is never put between an attribute and its mod
            let lines: Vec<&str> = m.lines().collect();
            for (i, l) in lines.iter().enumerate() {
                if l.starts_with("#[cfg_attr") {
                    assert!(lines[i + 1].starts_with("mod ") || lines[i + 1].starts_with("#[cfg_attr"), "{m}");
                }
            }
        }
    }
}
