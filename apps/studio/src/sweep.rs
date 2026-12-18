//! One build of each part: a new build takes the old one's place (the owner, 2026-12-18: "ต้องมีกำหนดใน
//! studio ให้ชัดเจน ว่าเวลา build หรือ debug ให้ทับไฟล์เก่า", "รวมทั้ง project ใหม่ๆ ที่เกิดขึ้นจาก studio ด้วย").
//!
//! Cargo never throws a build away. A part (a crate's library, a program, a test, a build script) is
//! kept under a hash of everything it was built with; when a dependency's version, the Rust compiler or
//! the flags change, the part is built again under a new hash and the old files stay beside it. A target
//! folder that is built every day grows by gigabytes a day (phai-browser's reached 88 GB, 2026-12-18).
//!
//! The rule, for every target folder Studio builds in or checks:
//! - **A part is kept once.** Cargo's fingerprint of each part names what it is (its package, its kind
//!   and target, its profile, its source, its features, the platform). Of the builds of one part, the
//!   newest stays; an older one goes once it is a day old (another session on another Rust may still be
//!   using it today; a day later it was replaced).
//! - **A build script's run follows its build**: it goes when the build it ran is gone.
//! - **Incremental notes** (`incremental/`) not written for a week go: they only speed up the next
//!   change, and rustc writes them again.
//! - **Nothing is touched while Cargo builds there**: the profile folder's `.cargo-lock` is taken first
//!   (a build started meanwhile waits for it), and a folder whose lock is held is left for next time.
//! - **What is not understood is kept**: a part whose fingerprint does not read stays.
//!
//! Both of Cargo's layouts: `build/<package>/<hash>/` (Cargo 1.100's, each part in one folder) and the
//! older `.fingerprint/<package>-<hash>/` with the part's files in `deps/` and `build/`.
//!
//! Studio sweeps after each build it runs (every project made in Studio is built so), and
//! `phai-studio check` sweeps every project of the workspace, so a target built by `cargo` alone is
//! kept the same way. `phai-studio sweep FOLDER` sweeps one target folder (or a project's).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// An older build of a part stays this long after it was built.
pub const REPLACED_AFTER: Duration = Duration::from_secs(24 * 60 * 60);
/// Incremental notes not written for this long go.
pub const NOTES_AFTER: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// What a sweep did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Swept {
    /// Builds of parts taken away (an older build of a part, a build script's run left behind).
    pub parts: usize,
    /// Incremental folders taken away.
    pub notes: usize,
    pub bytes: u64,
    /// Profile folders left alone because Cargo was building there.
    pub busy: Vec<PathBuf>,
}

impl Swept {
    fn add(&mut self, o: Swept) {
        self.parts += o.parts;
        self.notes += o.notes;
        self.bytes += o.bytes;
        self.busy.extend(o.busy);
    }

    /// One line for people, or None when nothing went.
    pub fn line(&self, target: &Path) -> Option<String> {
        if self.parts == 0 && self.notes == 0 {
            return None;
        }
        Some(format!("ลบงาน build เก่าที่มีตัวใหม่แทนแล้ว {} ชิ้น, incremental เก่า {} ชุด: คืนพื้นที่ {} ({}) (old builds replaced by newer ones taken away)", self.parts, self.notes, size(self.bytes), target.display()))
    }
}

/// `bytes` for people: MB below a GB.
pub fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else {
        format!("{:.0} MB", bytes as f64 / (1u64 << 20) as f64)
    }
}

/// The target folder a project builds in: the one its own way to build names (`target_dir` in
/// `[package.metadata.phai.build]`, as Phai Browser's `servo/target`), `CARGO_TARGET_DIR` when set,
/// else the nearest `target` Cargo made (its `CACHEDIR.TAG`) in the project's folder or a folder above
/// it (a workspace's).
pub fn target_of(project: &Path) -> Option<PathBuf> {
    if let Some(t) = crate::cargo::build_setup(project).target_dir.filter(|t| t.is_dir()) {
        return Some(t);
    }
    if let Some(t) = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from).filter(|t| t.is_dir()) {
        return Some(if t.is_absolute() { t } else { project.join(t) });
    }
    project.ancestors().map(|d| d.join("target")).find(|t| t.join("CACHEDIR.TAG").is_file())
}

/// Sweeps target folder `target` (see the module's words); `now` is the time it is.
pub fn sweep(target: &Path, now: SystemTime) -> Swept {
    let mut all = Swept::default();
    for p in profile_dirs(target) {
        all.add(sweep_profile(&p, now));
    }
    all
}

/// The profile folders in a target: `debug`, `release`, a profile of its own, and each under a
/// platform's folder (`x86_64-unknown-linux-gnu/debug`): every folder Cargo keeps its lock in.
fn profile_dirs(target: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for a in subdirs(target) {
        if a.join(".cargo-lock").is_file() {
            out.push(a.clone());
        }
        for b in subdirs(&a) {
            if b.join(".cargo-lock").is_file() {
                out.push(b);
            }
        }
    }
    out
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// A hash as Cargo writes it in a folder's or a file's name: 16 hex digits.
fn is_hash(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

/// One built part, as its fingerprint folder tells.
struct Part {
    /// What it is, but for its profile: a program built with other profile settings is the same
    /// program (checked or built counted in). None: a build script's run, or a fingerprint that does not read.
    group: Option<String>,
    /// Cargo's hash of its profile settings: with `group`, two builds of one part.
    profile: String,
    /// A build script's run (part of the package's library or program, never a part alone).
    run: bool,
    /// Its own fingerprint (the number its dependants name it by).
    own: Option<u64>,
    /// The fingerprints of the parts it was built with (its dependencies, its build script's run).
    uses: Vec<u64>,
    built: SystemTime,
    /// Checked only (`cargo check`, `cargo clippy`, rust-analyzer): metadata and no code. A check and
    /// a clippy of the same crate have the same fingerprint but for their folders (seen 2026-12-18):
    /// between such builds the older goes only when it was built from something else.
    checked: bool,
    /// What it was built from: the compiler, the flags, Cargo's settings and its dependencies' names
    /// and packages (their versions).
    from: String,
    /// Its hash, as in its file names.
    hash: String,
    /// The folders that are this part alone.
    dirs: Vec<PathBuf>,
}

/// Whether the files a part made (`outputs`, their extensions) are metadata alone: a check.
fn checked_only(outputs: &[String]) -> bool {
    outputs.iter().any(|x| x == "rmeta") && !outputs.iter().any(|x| matches!(x.as_str(), "rlib" | "exe" | "dll" | "so" | "dylib" | "a" | "lib" | "wasm" | "pdb" | ""))
}

/// Reads the fingerprint folder `fp` of a part whose package is `pkg` and hash `hash`; `outputs`, the
/// extensions of the files it made.
fn read_part(fp: &Path, pkg: &str, hash: &str, dirs: Vec<PathBuf>, outputs: &[String]) -> Option<Part> {
    let json = std::fs::read_dir(fp).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json"))?;
    let built = std::fs::metadata(&json).and_then(|m| m.modified()).ok()?;
    let kind = json.file_stem()?.to_string_lossy().to_string();
    // the part's own fingerprint: the file named as the json without `.json`, a u64 in little-endian hex
    let own = std::fs::read_to_string(fp.join(&kind)).ok().and_then(|t| le_hex(t.trim()));
    let v: Option<serde_json::Value> = std::fs::read_to_string(&json).ok().and_then(|t| serde_json::from_str(&t).ok());
    let from = v.as_ref().map_or_else(String::new, |v| {
        let mut deps: Vec<String> = v["deps"].as_array().map(|a| a.iter().map(|d| format!("{}:{}", d[0], d[1])).collect()).unwrap_or_default();
        deps.sort();
        format!("{}|{}|{}|{}", v["rustc"], v["rustflags"], v["config"], deps.join(","))
    });
    let checked = checked_only(outputs);
    let uses: Vec<u64> = v.as_ref().and_then(|v| v["deps"].as_array()).map(|a| a.iter().filter_map(|d| d.get(3).and_then(|n| n.as_u64())).collect()).unwrap_or_default();
    let run = v.is_some() && kind.starts_with("run-build-script");
    let (group, profile) = match &v {
        Some(v) if !run => {
            let field = |k: &str| v.get(k).map(|x| x.to_string());
            match (field("target"), field("profile"), field("path"), field("features"), field("compile_kind")) {
                (Some(t), Some(p), Some(s), Some(f), Some(c)) => (Some(format!("{pkg}|{kind}|{t}|{s}|{f}|{c}|{checked}")), p),
                _ => (None, String::new()),
            }
        }
        _ => (None, String::new()),
    };
    Some(Part { group, profile, run, own, uses, built, checked, from, hash: hash.to_string(), dirs })
}

/// Cargo's fingerprint file: the u64's eight bytes, little-endian, in hex.
fn le_hex(s: &str) -> Option<u64> {
    if !is_hash(s) {
        return None;
    }
    let mut b = [0u8; 8];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(u64::from_le_bytes(b))
}

/// The extension of a file a part made: after its name's first dot past the hash (`libx-<hash>.rlib`:
/// `rlib`; `x.exe`: `exe`; `x`, a program on Linux: nothing).
fn extension(file: &str) -> String {
    file.rsplit_once('.').map_or(String::new(), |(_, x)| x.to_ascii_lowercase())
}

/// The parts of profile folder `p`, in both of Cargo's layouts.
fn parts_of(p: &Path) -> Vec<Part> {
    let mut parts = Vec::new();
    // the older layout's files in deps/, by hash: what each part made
    let mut made: HashMap<String, Vec<String>> = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(p.join("deps")) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            let stem = n.split('.').next().unwrap_or("");
            if let Some((_, h)) = stem.rsplit_once('-').filter(|(_, h)| is_hash(h)) {
                // a dep-info file says nothing of what kind of build it was
                if !n.ends_with(".d") {
                    made.entry(h.to_string()).or_default().push(extension(&n));
                }
            }
        }
    }
    // Cargo 1.100: build/<package>/<hash>/fingerprint
    for pkg in subdirs(&p.join("build")) {
        for h in subdirs(&pkg) {
            let hash = name(&h);
            let fp = h.join("fingerprint");
            if is_hash(&hash) && fp.is_dir() {
                let outputs: Vec<String> = std::fs::read_dir(h.join("out")).map(|r| r.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| extension(&e.file_name().to_string_lossy())).filter(|x| x != "d").collect()).unwrap_or_default();
                if let Some(part) = read_part(&fp, &name(&pkg), &hash, vec![h.clone()], &outputs) {
                    parts.push(part);
                }
            }
        }
    }
    // before: .fingerprint/<package>-<hash>, build/<package>-<hash>, deps/*-<hash>.*
    for fp in subdirs(&p.join(".fingerprint")) {
        let n = name(&fp);
        let Some((pkg, hash)) = n.rsplit_once('-') else { continue };
        if !is_hash(hash) {
            continue;
        }
        let mut dirs = vec![fp.clone()];
        let b = p.join("build").join(&n);
        if b.is_dir() {
            dirs.push(b);
        }
        if let Some(part) = read_part(&fp, pkg, hash, dirs, made.get(hash).map_or(&[][..], |v| &v[..])) {
            parts.push(part);
        }
    }
    parts
}

/// Which of `parts` go at `now`. Each part's newest build is in use: the newest with the same profile
/// settings, the older ones too when they are twins (a check and a clippy: the same but for their
/// folders), and everything built within the day. What those were built with (their dependencies, a
/// build script and its run) is in use too, all the way down. The rest, a day old, goes: an older build
/// of a part, and what only it used (a profile changed: the whole older tree; a build script's run
/// whose build went). A part used both by the program and by build scripts and macros, built with two
/// profiles, is in use through each.
fn doomed(parts: &[Part], now: SystemTime) -> Vec<usize> {
    let old = |p: &Part| now.duration_since(p.built).is_ok_and(|d| d >= REPLACED_AFTER);
    let mut groups: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, p) in parts.iter().enumerate() {
        if let Some(g) = &p.group {
            groups.entry(g.as_str()).or_default().push(i);
        }
    }
    let mut live: Vec<usize> = Vec::new();
    for list in groups.values() {
        let Some(newest) = list.iter().copied().max_by_key(|&i| parts[i].built) else { continue };
        let n = &parts[newest];
        for &i in list {
            let p = &parts[i];
            let twin = (p.checked || n.checked) && p.from == n.from;
            if i == newest || (p.profile == n.profile && twin) {
                live.push(i);
            }
        }
    }
    // within the day, and what does not read: in use
    live.extend(parts.iter().enumerate().filter(|(_, p)| !old(p) || (p.group.is_none() && !p.run)).map(|(i, _)| i));
    let by_own: HashMap<u64, usize> = parts.iter().enumerate().filter_map(|(i, p)| p.own.map(|o| (o, i))).collect();
    let mut seen: HashSet<usize> = HashSet::new();
    while let Some(i) = live.pop() {
        if !seen.insert(i) {
            continue;
        }
        for u in &parts[i].uses {
            if let Some(&j) = by_own.get(u) {
                live.push(j);
            }
        }
    }
    (0..parts.len()).filter(|i| !seen.contains(i)).collect()
}

/// The bytes under `p` (links not followed).
fn bytes_in(p: &Path) -> u64 {
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    if m.is_dir() {
        std::fs::read_dir(p).map(|r| r.flatten().map(|e| bytes_in(&e.path())).sum()).unwrap_or(0)
    } else {
        m.len()
    }
}

/// Takes `p` away, file or folder; the bytes that went.
fn remove(p: &Path) -> u64 {
    let n = bytes_in(p);
    let gone = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    if gone.is_ok() { n } else { n.saturating_sub(bytes_in(p)) }
}

/// The newest time anything directly in `dir` (or `dir` itself) was written.
fn last_written(dir: &Path) -> Option<SystemTime> {
    let mut t = std::fs::metadata(dir).and_then(|m| m.modified()).ok();
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
            t = Some(t.map_or(m, |x| x.max(m)));
        }
    }
    t
}

fn sweep_profile(p: &Path, now: SystemTime) -> Swept {
    let mut s = Swept::default();
    // Cargo's lock for this folder: while we hold it no build begins here; held by a build, we wait for next time
    let lock = std::fs::OpenOptions::new().read(true).write(true).open(p.join(".cargo-lock"));
    let Ok(lock) = lock else { return s };
    if lock.try_lock().is_err() {
        s.busy.push(p.to_path_buf());
        return s;
    }
    let parts = parts_of(p);
    let gone = doomed(&parts, now);
    let hashes: HashSet<&str> = gone.iter().map(|&i| parts[i].hash.as_str()).collect();
    for &i in &gone {
        for d in &parts[i].dirs {
            s.bytes += remove(d);
        }
        s.parts += 1;
    }
    // the old layout's files of those parts in deps/: `libname-<hash>.rlib`, `name-<hash>.pdb`...
    if !hashes.is_empty() {
        if let Ok(rd) = std::fs::read_dir(p.join("deps")) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let stem = n.split('.').next().unwrap_or("");
                if stem.rsplit_once('-').is_some_and(|(_, h)| hashes.contains(h)) {
                    s.bytes += remove(&e.path());
                }
            }
        }
    }
    // a package folder (Cargo 1.100) with no build left in it
    for pkg in subdirs(&p.join("build")) {
        if std::fs::read_dir(&pkg).is_ok_and(|mut r| r.next().is_none()) {
            let _ = std::fs::remove_dir(&pkg);
        }
    }
    for d in subdirs(&p.join("incremental")) {
        if last_written(&d).is_some_and(|t| now.duration_since(t).is_ok_and(|a| a >= NOTES_AFTER)) {
            s.bytes += remove(&d);
            s.notes += 1;
        }
    }
    drop(lock);
    s
}

/// `phai-studio sweep [FOLDER]...`: each folder a target folder or a project's (its target found as
/// [`target_of`] does); none, this folder's.
pub fn main(args: &[String]) -> ! {
    crate::gen::attach_console_pub();
    let folders: Vec<PathBuf> = if args.is_empty() { vec![std::env::current_dir().unwrap_or_default()] } else { args.iter().map(PathBuf::from).collect() };
    let mut code = 0;
    for f in folders {
        let target = if f.join("CACHEDIR.TAG").is_file() { Some(f.clone()) } else { target_of(&f) };
        let Some(target) = target else {
            eprintln!("{}: ไม่พบโฟลเดอร์ target ที่ Cargo สร้าง (no target folder Cargo made)", f.display());
            code = 2;
            continue;
        };
        let s = sweep(&target, SystemTime::now());
        println!("{}", s.line(&target).unwrap_or_else(|| format!("ไม่มีงาน build เก่าให้ลบ (nothing old to take away) ({})", target.display())));
        for b in &s.busy {
            println!("  {} กำลัง build อยู่ ข้ามไปก่อน (Cargo is building there: left for next time)", b.display());
        }
    }
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    fn root(n: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("phai-sweep-{n}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&r);
        fs::create_dir_all(&r).unwrap();
        fs::write(r.join("CACHEDIR.TAG"), "Signature: 8a477f597d28d172789f06886806bc55\n").unwrap();
        fs::create_dir_all(r.join("debug")).unwrap();
        fs::write(r.join("debug/.cargo-lock"), "").unwrap();
        r
    }

    fn json(target: u64, features: &str, rustc: u64) -> String {
        json_with(target, features, rustc, 7, &[])
    }

    /// A fingerprint with its profile's hash and the fingerprints of what it was built with.
    fn json_with(target: u64, features: &str, rustc: u64, profile: u64, uses: &[u64]) -> String {
        let deps: Vec<String> = uses.iter().map(|u| format!(r#"[{u},"d{u}",false,{u}]"#)).collect();
        format!(r#"{{"rustc":{rustc},"features":"{features}","declared_features":"","target":{target},"profile":{profile},"path":9,"deps":[{}],"local":[],"rustflags":[],"config":1,"compile_kind":0}}"#, deps.join(","))
    }

    fn run_json(parent: u64) -> String {
        format!(r#"{{"rustc":1,"features":"","declared_features":"","target":0,"profile":0,"path":0,"deps":[[5,"build_script_build",false,{parent}]],"local":[],"rustflags":[],"config":0,"compile_kind":0}}"#)
    }

    fn le(n: u64) -> String {
        n.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }

    /// A part in Cargo 1.100's layout, built `age` ago; its folder.
    fn part_new(r: &Path, pkg: &str, hash: &str, kind: &str, body: &str, own: u64, age: Duration) -> PathBuf {
        let d = r.join("debug/build").join(pkg).join(hash);
        fs::create_dir_all(d.join("fingerprint")).unwrap();
        fs::create_dir_all(d.join("out")).unwrap();
        fs::write(d.join("out").join(format!("lib{pkg}-{hash}.rlib")), vec![0u8; 1000]).unwrap();
        fs::write(d.join("fingerprint").join(kind), le(own)).unwrap();
        let j = d.join("fingerprint").join(format!("{kind}.json"));
        fs::write(&j, body).unwrap();
        fs::File::options().write(true).open(&j).unwrap().set_modified(SystemTime::now() - age).unwrap();
        d
    }

    #[test]
    fn fingerprints_are_little_endian_hex() {
        // read from a real target: the file says 8faa9a0c74a9515e, its dependant names 6796399628571552399
        assert_eq!(le_hex("8faa9a0c74a9515e"), Some(6796399628571552399));
        assert_eq!(le_hex("8faa"), None);
        assert_eq!(le_hex("zzaa9a0c74a9515e"), None);
    }

    /// The same part built twice: the older goes once it is a day old; the newest always stays.
    #[test]
    fn an_older_build_of_a_part_goes_after_a_day() {
        let r = root("older");
        let old = part_new(&r, "serde", "00000000000000aa", "lib-serde", &json(3, "[]", 1), 11, 3 * DAY);
        let new = part_new(&r, "serde", "00000000000000bb", "lib-serde", &json(3, "[]", 2), 12, 2 * DAY);
        let s = sweep(&r, SystemTime::now());
        assert!(!old.exists() && new.exists());
        assert_eq!((s.parts, s.bytes > 1000), (1, true), "{s:?}");
        // swept again: nothing more
        assert_eq!(sweep(&r, SystemTime::now()).parts, 0);
        let _ = fs::remove_dir_all(&r);
    }

    /// A part checked only (metadata, no code), as `cargo check` and `cargo clippy` leave it.
    fn part_checked(r: &Path, pkg: &str, hash: &str, body: &str, own: u64, age: Duration) -> PathBuf {
        let d = part_new(r, pkg, hash, &format!("lib-{pkg}"), body, own, age);
        fs::remove_file(d.join("out").join(format!("lib{pkg}-{hash}.rlib"))).unwrap();
        fs::write(d.join("out").join(format!("lib{pkg}-{hash}.rmeta")), "m").unwrap();
        fs::write(d.join("out").join(format!("{pkg}-{hash}.d")), "d").unwrap();
        d
    }

    /// A check and a clippy of one crate (the same fingerprint but for their folders): twins, both stay
    /// however old; a check built on another compiler was replaced, and goes.
    #[test]
    fn a_check_and_a_clippy_are_twins() {
        let r = root("twins");
        let check = part_checked(&r, "app", "00000000000000aa", &json(3, "[]", 1), 11, 5 * DAY);
        let clippy = part_checked(&r, "app", "00000000000000bb", &json(3, "[]", 1), 12, 2 * DAY);
        assert_eq!(sweep(&r, SystemTime::now()).parts, 0);
        assert!(check.exists() && clippy.exists());
        let newer = part_checked(&r, "app", "00000000000000cc", &json(3, "[]", 2), 13, DAY / 2);
        let s = sweep(&r, SystemTime::now());
        assert_eq!(s.parts, 2, "{s:?}");
        assert!(!check.exists() && !clippy.exists() && newer.exists());
        let _ = fs::remove_dir_all(&r);
    }

    #[test]
    fn what_a_part_made_tells_a_check_from_a_build() {
        let x = |v: &[&str]| checked_only(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(x(&["rmeta"]));
        assert!(!x(&["rlib", "rmeta"]) && !x(&["exe", "pdb"]) && !x(&["dll", "rmeta"]) && !x(&[""]) && !x(&[]));
        assert_eq!((extension("libx-00000000000000aa.rlib"), extension("x.EXE"), extension("x")), ("rlib".to_string(), "exe".to_string(), String::new()));
    }

    /// Built within the day (another session on another Rust may be using it): both stay.
    #[test]
    fn a_build_from_today_stays() {
        let r = root("today");
        let a = part_new(&r, "serde", "00000000000000aa", "lib-serde", &json(3, "[]", 1), 11, Duration::from_secs(3600));
        let b = part_new(&r, "serde", "00000000000000bb", "lib-serde", &json(3, "[]", 2), 12, Duration::from_secs(60));
        assert_eq!(sweep(&r, SystemTime::now()).parts, 0);
        assert!(a.exists() && b.exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// Other features, another target (a test, the library), another package: other parts, all stay.
    #[test]
    fn different_parts_all_stay() {
        let r = root("different");
        let a = part_new(&r, "serde", "00000000000000aa", "lib-serde", &json(3, "[\\\"std\\\"]", 1), 11, 9 * DAY);
        let b = part_new(&r, "serde", "00000000000000bb", "lib-serde", &json(3, "[]", 1), 12, 2 * DAY);
        let c = part_new(&r, "serde", "00000000000000cc", "test-lib-serde", &json(4, "[]", 1), 13, 8 * DAY);
        let d = part_new(&r, "syn", "00000000000000dd", "lib-syn", &json(3, "[]", 1), 14, 8 * DAY);
        assert_eq!(sweep(&r, SystemTime::now()).parts, 0);
        assert!(a.exists() && b.exists() && c.exists() && d.exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// A build script's run goes with the build it ran; the run of the build that stays, stays (its
    /// library names it among what it was built with).
    #[test]
    fn a_build_scripts_run_follows_its_build() {
        let r = root("run");
        let old = part_new(&r, "app", "00000000000000a1", "build-script-build-script-build", &json(5, "[]", 1), 21, 3 * DAY);
        let new = part_new(&r, "app", "00000000000000a2", "build-script-build-script-build", &json(5, "[]", 2), 22, 2 * DAY);
        let run_old = part_new(&r, "app", "00000000000000b1", "run-build-script-build-script-build", &run_json(21), 31, 3 * DAY);
        let run_new = part_new(&r, "app", "00000000000000b2", "run-build-script-build-script-build", &run_json(22), 32, 2 * DAY);
        let lib_old = part_new(&r, "app", "00000000000000c1", "lib-app", &json_with(6, "[]", 1, 7, &[31]), 41, 3 * DAY);
        let lib_new = part_new(&r, "app", "00000000000000c2", "lib-app", &json_with(6, "[]", 2, 7, &[32]), 42, 2 * DAY);
        let s = sweep(&r, SystemTime::now());
        assert_eq!(s.parts, 3, "{s:?}");
        assert!(!old.exists() && !run_old.exists() && !lib_old.exists());
        assert!(new.exists() && run_new.exists() && lib_new.exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// The profile changed (Cargo.toml's `[profile.dev]`): the program built again with every library;
    /// a day later the older program and what only it used go.
    #[test]
    fn a_changed_profile_leaves_no_old_tree() {
        let r = root("profile");
        let lib_old = part_new(&r, "lib", "00000000000000a1", "lib-lib", &json_with(3, "[]", 1, 7, &[]), 11, 3 * DAY);
        let bin_old = part_new(&r, "app", "00000000000000b1", "bin-app", &json_with(4, "[]", 1, 7, &[11]), 21, 3 * DAY);
        let lib_new = part_new(&r, "lib", "00000000000000a2", "lib-lib", &json_with(3, "[]", 1, 8, &[]), 12, 2 * DAY);
        let bin_new = part_new(&r, "app", "00000000000000b2", "bin-app", &json_with(4, "[]", 1, 8, &[12]), 22, 2 * DAY);
        let s = sweep(&r, SystemTime::now());
        assert_eq!(s.parts, 2, "{s:?}");
        assert!(!lib_old.exists() && !bin_old.exists() && lib_new.exists() && bin_new.exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// One library used by the program and by a macro (built for the host with the build-override
    /// profile): two builds of one part, each in use, both stay however old.
    #[test]
    fn a_library_for_the_program_and_for_a_macro_stays_twice() {
        let r = root("host");
        let host = part_new(&r, "x", "00000000000000a1", "lib-x", &json_with(3, "[]", 1, 9, &[]), 11, 9 * DAY);
        let mac = part_new(&r, "m", "00000000000000a2", "lib-m", &json_with(5, "[]", 1, 9, &[11]), 12, 9 * DAY);
        let target = part_new(&r, "x", "00000000000000a3", "lib-x", &json_with(3, "[]", 1, 7, &[]), 13, 3 * DAY);
        let bin = part_new(&r, "app", "00000000000000a4", "bin-app", &json_with(4, "[]", 1, 7, &[12, 13]), 14, 3 * DAY);
        assert_eq!(sweep(&r, SystemTime::now()).parts, 0);
        assert!(host.exists() && mac.exists() && target.exists() && bin.exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// A fingerprint that does not read: kept, whatever its age.
    #[test]
    fn what_does_not_read_is_kept() {
        let r = root("unread");
        let a = part_new(&r, "odd", "00000000000000aa", "lib-odd", "not json", 1, 30 * DAY);
        let b = part_new(&r, "odd", "00000000000000bb", "lib-odd", "{\"rustc\":1}", 2, 20 * DAY);
        assert_eq!(sweep(&r, SystemTime::now()).parts, 0);
        assert!(a.exists() && b.exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// The layout before Cargo 1.100: the fingerprint folder, the build folder and the files in deps/
    /// of the older build go; the newer's and other parts' files stay.
    #[test]
    fn the_older_layout_is_swept_too() {
        let r = root("oldlayout");
        let p = r.join("debug");
        for (hash, rustc, age) in [("00000000000000aa", 1, 3 * DAY), ("00000000000000bb", 2, 2 * DAY)] {
            let fp = p.join(".fingerprint").join(format!("serde_json-{hash}"));
            fs::create_dir_all(&fp).unwrap();
            fs::write(fp.join("lib-serde_json"), le(rustc)).unwrap();
            let j = fp.join("lib-serde_json.json");
            fs::write(&j, json(3, "[]", rustc)).unwrap();
            fs::File::options().write(true).open(&j).unwrap().set_modified(SystemTime::now() - age).unwrap();
            fs::create_dir_all(p.join("build").join(format!("serde_json-{hash}/out"))).unwrap();
            fs::create_dir_all(p.join("deps")).unwrap();
            for f in [format!("libserde_json-{hash}.rlib"), format!("libserde_json-{hash}.rmeta"), format!("serde_json-{hash}.d"), format!("serde_json-{hash}.long-type-1.txt")] {
                fs::write(p.join("deps").join(f), "x").unwrap();
            }
        }
        fs::write(p.join("deps/other-00000000000000aa0.rlib"), "x").unwrap();
        let s = sweep(&r, SystemTime::now());
        assert_eq!(s.parts, 1, "{s:?}");
        assert!(!p.join(".fingerprint/serde_json-00000000000000aa").exists());
        assert!(!p.join("build/serde_json-00000000000000aa").exists());
        let left: Vec<String> = fs::read_dir(p.join("deps")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(left.iter().all(|n| !n.contains("-00000000000000aa.")), "{left:?}");
        assert_eq!(left.iter().filter(|n| n.contains("00000000000000bb")).count(), 4, "{left:?}");
        assert!(left.contains(&"other-00000000000000aa0.rlib".to_string()));
        let _ = fs::remove_dir_all(&r);
    }

    /// Cargo building there (its lock held): the folder is left alone and said to be busy.
    #[test]
    fn nothing_is_touched_while_cargo_builds() {
        let r = root("busy");
        let old = part_new(&r, "serde", "00000000000000aa", "lib-serde", &json(3, "[]", 1), 11, 3 * DAY);
        let _new = part_new(&r, "serde", "00000000000000bb", "lib-serde", &json(3, "[]", 2), 12, 2 * DAY);
        let held = fs::OpenOptions::new().read(true).write(true).open(r.join("debug/.cargo-lock")).unwrap();
        held.lock().unwrap();
        let s = sweep(&r, SystemTime::now());
        assert_eq!((s.parts, s.busy.len()), (0, 1), "{s:?}");
        assert!(old.exists());
        held.unlock().unwrap();
        assert_eq!(sweep(&r, SystemTime::now()).parts, 1);
        let _ = fs::remove_dir_all(&r);
    }

    /// Incremental notes not written for a week go; this week's stay.
    #[test]
    fn week_old_incremental_notes_go() {
        let r = root("notes");
        let inc = r.join("debug/incremental");
        for (n, age) in [("app-1a", 8 * DAY), ("lib-2b", DAY)] {
            let d = inc.join(n);
            fs::create_dir_all(d.join("s-1")).unwrap();
            fs::write(d.join("s-1/query-cache.bin"), vec![0u8; 500]).unwrap();
            for p in [d.join("s-1"), d.clone()] {
                age_dir(&p, SystemTime::now() - age);
            }
        }
        let s = sweep(&r, SystemTime::now());
        assert_eq!(s.notes, 1, "{s:?}");
        assert!(!inc.join("app-1a").exists() && inc.join("lib-2b").exists());
        let _ = fs::remove_dir_all(&r);
    }

    /// A folder's time set (on Windows a folder opens only with FILE_FLAG_BACKUP_SEMANTICS).
    fn age_dir(p: &Path, t: SystemTime) {
        #[cfg(windows)]
        let f = {
            use std::os::windows::fs::OpenOptionsExt;
            fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(p).unwrap()
        };
        #[cfg(not(windows))]
        let f = fs::File::open(p).unwrap();
        f.set_modified(t).unwrap();
    }

    /// The target of a project: its own, or its workspace's above it.
    #[test]
    fn a_projects_target_is_its_own_or_its_workspaces() {
        if std::env::var_os("CARGO_TARGET_DIR").is_some() {
            return;
        }
        let r = root("whose");
        let ws = r.parent().unwrap().join(format!("phai-sweep-ws-{}", std::process::id()));
        let _ = fs::remove_dir_all(&ws);
        fs::create_dir_all(ws.join("apps/app")).unwrap();
        fs::create_dir_all(ws.join("target")).unwrap();
        fs::write(ws.join("target/CACHEDIR.TAG"), "x").unwrap();
        assert_eq!(target_of(&ws.join("apps/app")), Some(ws.join("target")));
        fs::create_dir_all(ws.join("apps/app/target")).unwrap();
        fs::write(ws.join("apps/app/target/CACHEDIR.TAG"), "x").unwrap();
        assert_eq!(target_of(&ws.join("apps/app")), Some(ws.join("apps/app/target")));
        let _ = fs::remove_dir_all(&ws);
        let _ = fs::remove_dir_all(&r);
    }

    /// Real Cargo: a project built, then its dependency's version raised (a new build of the dependency
    /// and of the program, as `cargo update` does), its first build made two days old; the sweep takes
    /// the first away, and the next build finds everything built (nothing compiled again) and runs.
    #[test]
    fn cargo_finds_its_build_after_a_sweep() {
        let Some(cargo) = crate::cargo::find_cargo() else { return };
        let dir = std::env::temp_dir().join(format!("phai-sweep-cargo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("dep/src")).unwrap();
        fs::write(dir.join("Cargo.toml"), "[package]\nname = \"swept\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\ndep = { path = \"dep\" }\n\n[workspace]\n").unwrap();
        fs::write(dir.join("build.rs"), "fn main() { println!(\"cargo:rerun-if-changed=build.rs\"); }\n").unwrap();
        fs::write(dir.join("src/main.rs"), "fn main() { println!(\"{}\", dep::WORD); }\n").unwrap();
        fs::write(dir.join("dep/src/lib.rs"), "pub const WORD: &str = \"swept\";\n").unwrap();
        let version = |v: &str| fs::write(dir.join("dep/Cargo.toml"), format!("[package]\nname = \"dep\"\nversion = \"{v}\"\nedition = \"2021\"\n")).unwrap();
        let build = || {
            let o = std::process::Command::new(&cargo).args(["build", "--offline", "--message-format=json"]).env_remove("CARGO_TARGET_DIR").env_remove("RUSTFLAGS").current_dir(&dir).output().unwrap();
            assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8_lossy(&o.stdout).lines().filter(|l| l.contains("\"compiler-artifact\"")).filter(|l| l.contains("\"fresh\":false")).count()
        };
        version("0.1.0");
        assert!(build() > 0);
        // everything there now is the first build: two days old
        let target = dir.join("target");
        let mut first = Vec::new();
        let mut walk = vec![target.join("debug")];
        while let Some(d) = walk.pop() {
            for e in fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk.push(p);
                } else if p.extension().is_some_and(|x| x == "json") {
                    first.push(p);
                }
            }
        }
        for j in &first {
            fs::File::options().write(true).open(j).unwrap().set_modified(SystemTime::now() - 2 * DAY).unwrap();
        }
        version("0.2.0");
        assert!(build() > 0, "a new version: built again");
        let before = bytes_in(&target);
        let s = sweep(&target, SystemTime::now());
        // the dependency's old build and the program's (its build script keeps its hash: no dependency)
        assert!(s.parts >= 2 && s.bytes > 0, "{s:?}");
        assert_eq!(bytes_in(&target) + s.bytes, before, "what was counted went");
        assert_eq!(build(), 0, "after the sweep nothing is compiled again");
        let exe = target.join("debug").join(crate::cargo::exe_name("swept"));
        let out = std::process::Command::new(exe).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "swept");
        let _ = fs::remove_dir_all(&dir);
    }
}
