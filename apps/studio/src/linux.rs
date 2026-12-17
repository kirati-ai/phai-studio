//! A Windows-forms project made ready for Linux (Build > Platform: Linux; docs/linux-plan.md):
//! each form's `src/os/<form>_ui.rs` written (phai-form's `os`), and once, Cargo.toml taking
//! phai-ui with its feature `drawn` on Linux (phai-ui's names there are `phai_ui::os`'s, so the
//! program says `phai_ui` on both) and main.rs taking each form's `_ui` from `src/os/` there. The
//! program's own code is not touched: the same `<Form>Ui` and `<Form>Events` on both. phai-ui-os,
//! which passed `phai_ui::os` on as a crate of its own, is no longer written (2026-12-17): a
//! project that names it keeps it, and its `extern crate phai_ui_os as phai_ui` stays.

use std::path::Path;

use crate::web::{attributes_above, move_dependencies, NATIVE};

const WINDOWS: &str = "[target.'cfg(windows)'.dependencies]";
const LINUX: &str = "[target.'cfg(target_os = \"linux\")'.dependencies]";

/// phai-ui as Linux takes it: `dep` (`{ path = ".." }` or `{ git = .., tag = .. }`) with the forms Phai
/// draws itself and none of Windows' own features.
pub fn drawn_dependency(dep: &str) -> String {
    let inner = dep.trim().trim_start_matches('{').trim_end_matches('}').trim();
    format!("phai-ui = {{ {inner}, default-features = false, features = [\"drawn\"] }}")
}

/// The project's Cargo.toml taking phai-ui's drawn forms on Linux: phai-ui and windows moved to
/// Windows' own dependencies (from the web's "not the web" table too, which Linux is not either),
/// phai-ui again in Linux's with `drawn`. `dep` is phai-ui's source. Once is enough; a second time
/// changes nothing, nor does a project already on phai-ui-os.
pub fn os_cargo_toml(text: &str, dep: &str) -> String {
    if text.contains("phai-ui-os") || text.contains(LINUX) || drawn_elsewhere(text) {
        return text.to_string();
    }
    if text.contains(NATIVE) {
        // built for the web before: phai-ui is in the table for all but the web
        let mut s = text.replace(NATIVE, WINDOWS).trim_end().to_string();
        s.push_str(&format!("\n\n{LINUX}\n{}\n", drawn_dependency(dep)));
        return s;
    }
    move_dependencies(text, &["phai-ui", "windows"], WINDOWS, &[LINUX.to_string(), drawn_dependency(dep)])
}

/// phai-ui's drawn forms taken already under a table of its own that Linux reads (`cfg(not(windows))`, `cfg(unix)`:
/// Phai Studio's own Cargo.toml): a second phai-ui for Linux would be one too many.
fn drawn_elsewhere(text: &str) -> bool {
    let mut table = "";
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            table = l;
        } else if table.starts_with("[target.") && table != WINDOWS && !table.contains("wasm") && l.starts_with("phai-ui ") && l.contains("drawn") {
            return true;
        }
    }
    false
}

/// main.rs with each form's `_ui` module taken from `src/os/` on Linux.
pub fn os_main_rs(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate() {
        if let Some(m) = l.trim().strip_prefix("mod ").and_then(|r| r.strip_suffix(';')) {
            // a mod whose file is named already for every system (`#[path = ...]`) keeps it: a second path is an error
            let attrs = attributes_above(&lines, i);
            if m.ends_with("_ui") && !attrs.contains("target_os") && !attrs.contains("#[path") {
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
    let new_toml = os_cargo_toml(&toml, &crate::project::library_dependency(&crate::project::phai_ui_path()));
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
    const DRAWN: &str = "phai-ui = { path = \"ui\", default-features = false, features = [\"drawn\"] }";

    #[test]
    fn cargo_toml_takes_phai_ui_drawn_on_linux() {
        let t = os_cargo_toml(TOML, "{ path = \"ui\" }");
        assert!(t.contains("[target.'cfg(windows)'.dependencies]\nphai-ui = { path = \"../phai-ui\" }\nwindows = { version = \"0.62\", features = [\n    \"Win32_Foundation\",\n] }\n"));
        assert!(t.contains(&format!("[target.'cfg(target_os = \"linux\")'.dependencies]\n{DRAWN}")), "{t}");
        assert!(t.contains("[dependencies]\nregex = \"1\""), "the rest stay");
        assert!(t.find("[profile.release]") > t.find("drawn"), "before the next table");
        assert_eq!(os_cargo_toml(&t, "x"), t, "once");
        // the checker in Build sees no Windows-only phai-ui for Linux: the drawn one is Linux's
        assert_eq!(crate::cargo::windows_only_in(&t), None);
        // a git source keeps its tag
        assert_eq!(drawn_dependency("{ git = \"https://x\", tag = \"v1\" }"), "phai-ui = { git = \"https://x\", tag = \"v1\", default-features = false, features = [\"drawn\"] }");
        // after the web: Windows' table is the web's "not the web" one, now Windows' alone
        let web = crate::web::web_cargo_toml(TOML, "{ path = \"web\" }");
        let both = os_cargo_toml(&web, "{ path = \"ui\" }");
        assert!(!both.contains("not(target_arch"), "{both}");
        assert!(both.contains("[target.'cfg(windows)'.dependencies]\nphai-ui") && both.contains("phai-web = ") && both.contains(DRAWN));
        assert_eq!(crate::cargo::windows_only_in(&both), None);
        // and the web after Linux keeps both
        let then_web = crate::web::web_cargo_toml(&os_cargo_toml(TOML, "{ path = \"ui\" }"), "{ path = \"web\" }");
        assert!(then_web.contains(DRAWN) && then_web.contains("phai-web") && then_web.contains("[target.'cfg(windows)'.dependencies]\nphai-ui"), "{then_web}");
        // phai-ui from the workspace
        let ws = os_cargo_toml("[dependencies]\nphai-ui.workspace = true\n", "{ path = \"ui\" }");
        assert!(ws.contains("[target.'cfg(windows)'.dependencies]\nphai-ui.workspace = true"), "{ws}");
        // a project on phai-ui-os (written before 2026-12-17) is left as it is
        // phai-ui's drawn forms already under a table Linux reads (Studio's own Cargo.toml): left as it is
        let studio = "[target.'cfg(windows)'.dependencies]\nphai-ui = { path = \"ui\" }\n\n[target.'cfg(not(windows))'.dependencies]\n# drawn\nphai-ui = { path = \"ui\", default-features = false, features = [\"drawn\"] }\n";
        assert_eq!(os_cargo_toml(studio, "{ path = \"ui\" }"), studio);
        let old = "[target.'cfg(target_os = \"linux\")'.dependencies]\nphai-ui-os = { path = \"os\" }\n";
        assert_eq!(os_cargo_toml(old, "{ path = \"ui\" }"), old);
        // a project with Windows' own crates in their table already: one table, phai-ui in it, Linux's after it
        let own = "[dependencies]\nphai-ui = { path = \"ui\" }\nphai-sql = \"1\"\n\n[target.'cfg(windows)'.dependencies]\n# the SQL boxes\nphai-editor = { path = \"ed\" }\n\n[dev-dependencies]\nrusqlite = \"0.32\"\n";
        let t = os_cargo_toml(own, "{ path = \"ui\" }");
        assert_eq!(t.matches("[target.'cfg(windows)'.dependencies]").count(), 1, "{t}");
        assert!(t.contains(&format!("[target.'cfg(windows)'.dependencies]\nphai-ui = {{ path = \"ui\" }}\n# the SQL boxes\nphai-editor = {{ path = \"ed\" }}\n\n[target.'cfg(target_os = \"linux\")'.dependencies]\n{DRAWN}\n\n[dev-dependencies]\nrusqlite")), "{t}");
        assert!(t.contains("[dependencies]\nphai-sql = \"1\""), "{t}");
        assert_eq!(os_cargo_toml(&t, "x"), t, "once");
    }

    #[test]
    fn main_rs_takes_the_forms_code_from_os_on_linux() {
        let main = "#![windows_subsystem = \"windows\"]\n\nmod main_window;\nmod main_window_ui;\nmod text;\n\nfn main() {}\n";
        let m = os_main_rs(main);
        assert!(!m.contains("extern crate"), "phai-ui is phai_ui on both");
        assert!(m.contains("#[cfg_attr(target_os = \"linux\", path = \"os/main_window_ui.rs\")]\nmod main_window_ui;"));
        assert_eq!(os_main_rs(&m), m, "once");
        // a mod under its own cfg keeps it, the path beside it
        let gated = os_main_rs("#[cfg(windows)]\nmod a_ui;\n");
        assert_eq!(gated, "#[cfg(windows)]\n#[cfg_attr(target_os = \"linux\", path = \"os/a_ui.rs\")]\nmod a_ui;\n");
        // a mod whose path is named for every system keeps it alone (Studio's own frame_ui on Linux)
        let named = "#[cfg(not(windows))]\n#[path = \"os/frame_ui.rs\"]\nmod frame_ui;\n";
        assert_eq!(os_main_rs(named), named);
        // the web's lines and Linux's together, in either order, each once
        let web_then_os = os_main_rs(&crate::web::web_main_rs(main));
        let os_then_web = crate::web::web_main_rs(&os_main_rs(main));
        for m in [&web_then_os, &os_then_web] {
            assert_eq!(m.matches("path = \"web/main_window_ui.rs\"").count(), 1, "{m}");
            assert_eq!(m.matches("path = \"os/main_window_ui.rs\"").count(), 1, "{m}");
            assert_eq!(m.matches("extern crate").count(), 1, "the web's alone: {m}");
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
