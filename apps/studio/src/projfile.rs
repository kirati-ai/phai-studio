//! Phai Studio's project files, as Visual Studio's `.csproj` and `.sln`: `<name>.phj` beside a
//! project's Cargo.toml says what the project is and opens it with a double-click; `<name>.phw`,
//! a workspace, names several projects so they open together. Both are a small part of TOML,
//! read and written here (docs/phaiproject.md). What Cargo.toml already keeps (the icon, a web
//! app's settings, the version) stays there and is not repeated.

use std::path::{Path, PathBuf};

/// A project file's extension: Phai proJect.
pub const PROJECT_EXT: &str = "phj";
/// A workspace file's extension: Phai Workspace.
pub const WORKSPACE_EXT: &str = "phw";

/// The languages a project is written in (`language` in its `.phj`): its key, its name (English,
/// Thai in text.rs), and how Start runs it.
pub const LANGUAGES: [(&str, &str); 3] = [
    ("rust", "Rust (Windows and Linux programs)"),
    ("rust-web", "Rust on the web (WebAssembly, PWA)"),
    ("phs", "ภาษาไผ่ · PHS (websites)"),
];

/// A `.phj`: one project.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Project {
    /// What the project is written in ([`LANGUAGES`]): `rust`, `rust-web`, `phs`; empty = `rust`
    /// (or `phs` for a site made before the key, known by its Cargo.toml: [`language_of`]).
    pub language: String,
    /// The name people read (Thai or English); the folder's name when empty.
    pub name: String,
    /// One line on what the project is.
    pub about: String,
    /// The project's Cargo.toml (a crate or a workspace), from the `.phj`'s folder.
    pub cargo: String,
    /// What opens first: a form or a code file, from the `.phj`'s folder; empty = the main form,
    /// else `src/main.rs`, else Cargo.toml.
    pub open: String,
    /// Where the source is kept, e.g. its GitHub page.
    pub repository: String,
    /// The project's icon folder (Phai's SVG icons, icons.rs), from the `.phj`'s folder; empty = `icons`.
    pub icons: String,
    /// The project's cursors (Phai's SVG cursors, one a CSS `cursor` keyword), from the `.phj`'s
    /// folder; empty = `cursors`.
    pub cursors: String,
    /// `false` for a project that is not of the Phai family (a client's job, as HELIX): it does not take
    /// the Phai License, and the garden check does not look for it; empty = of the family.
    pub family: String,
}

/// A `.phw`: several projects opened together.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Workspace {
    pub name: String,
    pub about: String,
    /// Each project as written: a `.phj` or a folder, from the `.phw`'s folder.
    pub projects: Vec<String>,
    /// Folders beside it the owner keeps out of it (`outside = "a, b"`): copies, tries; Studio's
    /// check of the workspace says nothing of them.
    pub outside: Vec<String>,
}

/// Is `path` a project file (`.phj`)?
pub fn is_project_file(path: &Path) -> bool {
    has_ext(path, PROJECT_EXT)
}

/// Is `path` a workspace file (`.phw`)?
pub fn is_workspace_file(path: &Path) -> bool {
    has_ext(path, WORKSPACE_EXT)
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// One line of the file: a key and its string, the start of a `[[table]]`, or nothing.
#[derive(Debug, PartialEq)]
enum Line {
    Blank,
    Table(String),
    Pair(String, String),
}

/// Reads one line: `key = "value"` (with `\"`, `\\`, `\n`, `\t`), `[[table]]`, or a `#` comment.
fn line(text: &str) -> Result<Line, String> {
    let s = text.trim();
    if s.is_empty() || s.starts_with('#') {
        return Ok(Line::Blank);
    }
    if let Some(rest) = s.strip_prefix("[[") {
        let Some(name) = rest.split_once("]]").map(|(n, after)| (n.trim(), after.trim())).filter(|(_, after)| after.is_empty() || after.starts_with('#')).map(|(n, _)| n) else {
            return Err("a table's name is not closed with ]]".into());
        };
        return Ok(Line::Table(name.to_string()));
    }
    if s.starts_with('[') {
        return Err("only [[project]] tables are known here".into());
    }
    let Some((key, rest)) = s.split_once('=') else { return Err("expected key = \"value\"".into()) };
    let key = key.trim();
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("not a key: {key}"));
    }
    let rest = rest.trim_start();
    let Some(body) = rest.strip_prefix('"') else { return Err(format!("{key}: a value is text in \"quotes\"")) };
    let mut value = String::new();
    let mut chars = body.chars();
    loop {
        match chars.next() {
            None => return Err(format!("{key}: the text is not closed with \"")),
            Some('"') => break,
            Some('\\') => match chars.next() {
                Some('"') => value.push('"'),
                Some('\\') => value.push('\\'),
                Some('n') => value.push('\n'),
                Some('t') => value.push('\t'),
                other => return Err(format!("{key}: unknown escape \\{}", other.map(String::from).unwrap_or_default())),
            },
            Some(c) => value.push(c),
        }
    }
    let after = chars.as_str().trim();
    if !after.is_empty() && !after.starts_with('#') {
        return Err(format!("{key}: something after the value"));
    }
    Ok(Line::Pair(key.to_string(), value))
}

/// Each line read, with its number from 1 for errors.
fn lines(text: &str) -> Result<Vec<Line>, String> {
    text.lines().enumerate().map(|(i, l)| line(l).map_err(|e| format!("line {}: {e}", i + 1))).collect()
}

impl Project {
    /// Reads a `.phj`. Keys it does not know are passed over, so a newer Studio's file still opens.
    pub fn parse(text: &str) -> Result<Project, String> {
        let mut p = Project::default();
        for l in lines(text)? {
            match l {
                Line::Table(name) => return Err(format!("a project file has no [[{name}]]")),
                Line::Pair(k, v) => match k.as_str() {
                    "language" => p.language = v,
                    "name" => p.name = v,
                    "about" => p.about = v,
                    "cargo" => p.cargo = v,
                    "open" => p.open = v,
                    "repository" => p.repository = v,
                    "icons" => p.icons = v,
                    "cursors" => p.cursors = v,
                    "family" => p.family = v,
                    _ => {}
                },
                Line::Blank => {}
            }
        }
        Ok(p)
    }

    /// The text of a `.phj`: what is set, in a fixed order, under a line saying what the file is.
    pub fn write(&self) -> String {
        let mut out = String::from("# Phai Studio project: double-click to open it in Phai Studio (docs/phaiproject.md).\n");
        for (k, v) in [("language", &self.language), ("name", &self.name), ("about", &self.about), ("cargo", &self.cargo), ("open", &self.open), ("repository", &self.repository), ("icons", &self.icons), ("cursors", &self.cursors), ("family", &self.family)] {
            if !v.is_empty() {
                out += &format!("{k} = {}\n", quote(v));
            }
        }
        out
    }

    /// Reads the `.phj` at `path`.
    pub fn read(path: &Path) -> Result<Project, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Project::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The name shown for the project in `dir`: its name, else the folder's.
    pub fn display_name(&self, dir: &Path) -> String {
        if self.name.trim().is_empty() {
            dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
        } else {
            self.name.clone()
        }
    }

    /// Whether the project is of the Phai family (and so takes the Phai License): all but `family = false`.
    pub fn is_family(&self) -> bool {
        !matches!(self.family.trim().to_ascii_lowercase().as_str(), "false" | "no")
    }

    /// The file to open first, if the project names one and it is there.
    pub fn open_file(&self, dir: &Path) -> Option<PathBuf> {
        (!self.open.trim().is_empty()).then(|| dir.join(&self.open)).filter(|p| p.is_file())
    }
}

impl Workspace {
    /// Reads a `.phw`: its name and about, then a `[[project]]` with a `path` for each project.
    pub fn parse(text: &str) -> Result<Workspace, String> {
        let mut w = Workspace::default();
        // In a [[project]] table, and whether it has its path yet; with its line, for the error.
        let mut open: Option<(usize, bool)> = None;
        for (i, l) in lines(text)?.into_iter().enumerate() {
            match l {
                Line::Table(name) if name == "project" => {
                    if let Some((at, false)) = open {
                        return Err(format!("line {at}: a [[project]] without its path"));
                    }
                    open = Some((i + 1, false));
                }
                Line::Table(name) => return Err(format!("line {}: a workspace file has no [[{name}]]", i + 1)),
                Line::Pair(k, v) => match (open, k.as_str()) {
                    (None, "name") => w.name = v,
                    (None, "about") => w.about = v,
                    (None, "outside") => w.outside = v.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect(),
                    (Some((at, false)), "path") => {
                        if v.trim().is_empty() {
                            return Err(format!("line {}: a project's path is empty", i + 1));
                        }
                        w.projects.push(v);
                        open = Some((at, true));
                    }
                    (Some((_, true)), "path") => return Err(format!("line {}: a [[project]] has one path", i + 1)),
                    _ => {}
                },
                Line::Blank => {}
            }
        }
        if let Some((at, false)) = open {
            return Err(format!("line {at}: a [[project]] without its path"));
        }
        Ok(w)
    }

    /// The text of a `.phw` (workspaces are written by hand today; kept beside `parse`).
    #[allow(dead_code)]
    pub fn write(&self) -> String {
        let mut out = String::from("# Phai Studio workspace: the projects that open together (docs/phaiproject.md).\n");
        let outside = self.outside.join(", ");
        for (k, v) in [("name", &self.name), ("about", &self.about), ("outside", &outside)] {
            if !v.is_empty() {
                out += &format!("{k} = {}\n", quote(v));
            }
        }
        for p in &self.projects {
            out += &format!("\n[[project]]\npath = {}\n", quote(p));
        }
        out
    }

    pub fn read(path: &Path) -> Result<Workspace, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Workspace::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Each project's folder, for a workspace file at `file`: a `.phj`'s folder, or the folder
    /// named. Written with `\` or `/`.
    pub fn project_dirs(&self, file: &Path) -> Vec<PathBuf> {
        let base = file.parent().unwrap_or(Path::new("."));
        self.projects
            .iter()
            .map(|p| {
                let full = base.join(p.replace('\\', "/"));
                if is_project_file(&full) {
                    full.parent().map(Path::to_path_buf).unwrap_or(full)
                } else {
                    full
                }
            })
            .collect()
    }
}

/// `v` as TOML's basic string.
fn quote(v: &str) -> String {
    let mut s = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => s += "\\\"",
            '\\' => s += "\\\\",
            '\n' => s += "\\n",
            '\t' => s += "\\t",
            c => s.push(c),
        }
    }
    s + "\""
}

/// The project file in `dir`: the `.phj` named as the folder, else the first by name.
pub fn project_file_in(dir: &Path) -> Option<PathBuf> {
    let named = dir.file_name().map(|n| dir.join(format!("{}.{PROJECT_EXT}", n.to_string_lossy())));
    if let Some(p) = named.filter(|p| p.is_file()) {
        return Some(p);
    }
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_file() && is_project_file(p)).collect();
    all.sort();
    all.into_iter().next()
}

/// A new project's file in `dir`, `<folder>.phj`, naming its Cargo.toml - unless it has one.
pub fn write_new(dir: &Path) -> std::io::Result<()> {
    if project_file_in(dir).is_some() {
        return Ok(());
    }
    let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "project".into());
    let p = Project { name: name.clone(), cargo: "Cargo.toml".into(), ..Project::default() };
    std::fs::write(dir.join(format!("{name}.{PROJECT_EXT}")), p.write())
}

/// Puts `language = "..."` at the head of the `.phj` in `dir` (after its comment lines), or changes
/// the one there; every other line stays as it is, keys a newer Studio wrote among them.
pub fn set_language(dir: &Path, language: &str) -> std::io::Result<()> {
    let Some(file) = project_file_in(dir) else { return Ok(()) };
    let text = std::fs::read_to_string(&file)?;
    let line = format!("language = {}", quote(language));
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if let Some(l) = lines.iter_mut().find(|l| l.trim_start().starts_with("language") && l.trim_start()["language".len()..].trim_start().starts_with('=')) {
        *l = line;
    } else {
        let at = lines.iter().take_while(|l| l.trim_start().starts_with('#')).count();
        lines.insert(at, line);
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    std::fs::write(&file, lines.join(nl) + nl)
}

/// The language of the project in `dir`: its `.phj`'s; without one, `phs` for a site of ภาษาไผ่
/// (`[package.metadata.phs]`), else `rust`.
pub fn language_of(dir: &Path) -> String {
    let said = project_in(dir).map(|p| p.language.trim().to_string()).filter(|l| !l.is_empty());
    said.unwrap_or_else(|| if crate::phs::is_site(dir) { "phs".into() } else { "rust".into() })
}

/// The project in `dir`, if it has a project file that reads.
pub fn project_in(dir: &Path) -> Option<Project> {
    project_file_in(dir).and_then(|p| Project::read(&p).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHJ: &str = r#"# Phai Studio project
name = "Phai OS"
about = "ระบบปฏิบัติการของ Phai: \"Server\" และ Desktop" # a comment after
cargo = "Cargo.toml"
open = "crates/phai/src/main.rs"
repository = "https://github.com/kirati-ai/phai-os"
later = "a key a newer Studio writes"
"#;

    #[test]
    fn a_project_reads() {
        let p = Project::parse(PHJ).unwrap();
        assert_eq!(p.name, "Phai OS");
        assert_eq!(p.about, "ระบบปฏิบัติการของ Phai: \"Server\" และ Desktop", "Thai and an escaped quote; the comment after is not the value's");
        assert_eq!(p.cargo, "Cargo.toml");
        assert_eq!(p.open, "crates/phai/src/main.rs");
        assert_eq!(p.repository, "https://github.com/kirati-ai/phai-os");
        assert!(p.is_family(), "no `family` key: of the family");
        assert!(!Project::parse("family = \"false\"").unwrap().is_family() && !Project::parse("family = \"No\"").unwrap().is_family());
    }

    #[test]
    fn a_project_written_reads_back_the_same() {
        let p = Project { language: String::new(), name: "ไผ่ \\ \"ทดสอบ\"".into(), about: "two\nlines\tand a tab".into(), cargo: "Cargo.toml".into(), open: String::new(), repository: "r".into(), icons: "assets/icons".into(), cursors: "assets/cursors".into(), family: "false".into() };
        let text = p.write();
        assert!(text.starts_with("# Phai Studio project"), "{text}");
        assert!(!text.contains("open ="), "what is not set is not written: {text}");
        assert_eq!(Project::parse(&text).unwrap(), p);
    }

    #[test]
    fn errors_name_their_line() {
        assert_eq!(Project::parse("name = \"a\"\nabout = b\n").unwrap_err(), "line 2: about: a value is text in \"quotes\"");
        assert_eq!(Project::parse("name = \"not closed\n").unwrap_err(), "line 1: name: the text is not closed with \"");
        assert_eq!(Project::parse("name = \"a\" b\n").unwrap_err(), "line 1: name: something after the value");
        assert_eq!(Project::parse("[package]\n").unwrap_err(), "line 1: only [[project]] tables are known here");
        assert_eq!(Project::parse("na me = \"a\"\n").unwrap_err(), "line 1: not a key: na me");
        assert_eq!(Project::parse("x = \"\\q\"\n").unwrap_err(), "line 1: x: unknown escape \\q");
        assert!(Project::parse("[[project]]\npath = \"a\"\n").unwrap_err().contains("no [[project]]"));
    }

    const PHW: &str = r#"name = "Phai"
about = "ไผ่ดิจิทัล"

[[project]]
path = "phai-os/phai-os.phj"

[[project]]
path = "phai-sql"
"#;

    #[test]
    fn a_workspace_reads_and_finds_its_projects() {
        let w = Workspace::parse(PHW).unwrap();
        assert_eq!((w.name.as_str(), w.about.as_str()), ("Phai", "ไผ่ดิจิทัล"));
        assert_eq!(w.projects, ["phai-os/phai-os.phj", "phai-sql"]);
        let dirs = w.project_dirs(Path::new("D:/Project.Rust/Phai.phw"));
        assert_eq!(dirs, [PathBuf::from("D:/Project.Rust/phai-os"), PathBuf::from("D:/Project.Rust/phai-sql")], "a .phj's folder, or the folder named");
        assert_eq!(Workspace::parse(&w.write()).unwrap(), w, "written, it reads back the same");
    }

    #[test]
    fn a_workspace_project_needs_one_path() {
        assert_eq!(Workspace::parse("[[project]]\nname = \"x\"\n").unwrap_err(), "line 1: a [[project]] without its path");
        assert_eq!(Workspace::parse("[[project]]\n[[project]]\npath = \"a\"\n").unwrap_err(), "line 1: a [[project]] without its path");
        assert_eq!(Workspace::parse("[[project]]\npath = \"a\"\npath = \"b\"\n").unwrap_err(), "line 3: a [[project]] has one path");
        assert_eq!(Workspace::parse("[[project]]\npath = \" \"\n").unwrap_err(), "line 2: a project's path is empty");
        assert_eq!(Workspace::parse("[[crate]]\n").unwrap_err(), "line 1: a workspace file has no [[crate]]");
    }

    #[test]
    fn the_project_file_in_a_folder() {
        let dir = std::env::temp_dir().join(format!("phai-projfile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        assert_eq!(project_file_in(&dir), None, "no .phj: none");
        std::fs::write(dir.join("b.phj"), "name = \"B\"\n").unwrap();
        std::fs::write(dir.join("a.phj"), "name = \"A\"\n").unwrap();
        assert_eq!(project_file_in(&dir), Some(dir.join("a.phj")), "the first by name");
        let own = dir.join(format!("{}.phj", dir.file_name().unwrap().to_string_lossy()));
        std::fs::write(&own, "name = \"Own\"\nopen = \"src/main.rs\"\n").unwrap();
        assert_eq!(project_file_in(&dir), Some(own.clone()), "the one named as the folder first");
        let p = project_in(&dir).unwrap();
        assert_eq!(p.display_name(&dir), "Own");
        assert_eq!(p.open_file(&dir), None, "src/main.rs is not there yet");
        std::fs::write(dir.join("src").join("main.rs"), "fn main() {}\n").unwrap();
        assert_eq!(p.open_file(&dir), Some(dir.join("src/main.rs")));
        assert_eq!(Project::default().display_name(&dir), dir.file_name().unwrap().to_string_lossy(), "no name: the folder's");
        assert!(is_project_file(&own) && is_workspace_file(Path::new("x.PHW")) && !is_project_file(Path::new("x.phf")));
        write_new(&dir).unwrap();
        assert_eq!(project_in(&dir).unwrap().name, "Own", "a project file there already is kept");
        let fresh = dir.join("fresh");
        std::fs::create_dir_all(&fresh).unwrap();
        write_new(&fresh).unwrap();
        let p = Project::read(&fresh.join("fresh.phj")).unwrap();
        assert_eq!((p.name.as_str(), p.cargo.as_str()), ("fresh", "Cargo.toml"), "a new project's file names the folder and its Cargo.toml");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A project's language at the head of its `.phj`: put under its comment lines, changed in
    /// place, the other lines (a newer Studio's keys too) kept; read back; without one, a site by its
    /// Cargo.toml, else Rust.
    #[test]
    fn a_project_says_its_language_first() {
        let dir = std::env::temp_dir().join(format!("phai-projfile-lang-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(language_of(&dir), "rust", "nothing there: Rust");
        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"x\"\n\n[package.metadata.phs]\n").unwrap();
        assert_eq!(language_of(&dir), "phs", "a site made before the key");
        let phj = dir.join(format!("{}.phj", dir.file_name().unwrap().to_string_lossy()));
        std::fs::write(&phj, "# Phai Studio project\r\n# second comment\r\nname = \"ร้าน\"\r\nlater = \"a newer key\"\r\n").unwrap();
        set_language(&dir, "rust-web").unwrap();
        assert_eq!(std::fs::read_to_string(&phj).unwrap(), "# Phai Studio project\r\n# second comment\r\nlanguage = \"rust-web\"\r\nname = \"ร้าน\"\r\nlater = \"a newer key\"\r\n");
        assert_eq!(language_of(&dir), "rust-web", "the .phj says it, over Cargo.toml");
        set_language(&dir, "phs").unwrap();
        let text = std::fs::read_to_string(&phj).unwrap();
        assert_eq!(text.matches("language").count(), 1, "changed in place: {text}");
        assert_eq!(project_in(&dir).unwrap().language, "phs");
        assert!(Project { language: "phs".into(), name: "x".into(), ..Project::default() }.write().lines().nth(1) == Some("language = \"phs\""), "written first");
        assert!(LANGUAGES.iter().any(|l| l.0 == "rust") && LANGUAGES.len() == 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A site `phs convert` made from PHP: its `.phj`, as phs writes it, is a PHS project that
    /// opens its report (CONVERT.md) first.
    #[test]
    fn a_converted_site_opens_its_report() {
        let dir = std::env::temp_dir().join(format!("phai-projfile-conv-{}", std::process::id())).join("erp3");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("erp3.phj"), "# Phai Studio project: a website of ภาษาไผ่ · PHS converted from PHP (phs convert).\nlanguage = \"phs\"\nname = \"phaierp\"\nabout = \"แปลงจาก PHP ด้วย phs convert\"\ncargo = \"Cargo.toml\"\nopen = \"CONVERT.md\"\n").unwrap();
        let p = project_in(&dir).expect("read");
        assert_eq!((p.language.as_str(), p.name.as_str()), ("phs", "phaierp"));
        assert_eq!(language_of(&dir), "phs");
        assert_eq!(p.open_file(&dir), None, "the report not there yet: nothing named opens");
        std::fs::write(dir.join("CONVERT.md"), "# รายงาน\n").unwrap();
        assert_eq!(p.open_file(&dir), Some(dir.join("CONVERT.md")));
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
}
