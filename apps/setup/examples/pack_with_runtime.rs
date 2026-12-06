//! Packs a program into a setup that needs Phai Web Runtime, as Phai Studio's Publish does for a
//! program whose forms show web pages (docs/webview.md, plan ว5): to try the runtime installed once
//! for several programs.
//!
//!   cargo run -p phai-setup --example pack_with_runtime -- NAME PROGRAM.exe RUNTIME-SETUP.exe OUT-SETUP.exe
//!
//! The setup is phai-setup (target/release/phai-setup.exe: `cargo build --release -p phai-setup`).

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [name, exe, runtime, out] = &a[..] else {
        eprintln!("pack_with_runtime NAME PROGRAM.exe RUNTIME-SETUP.exe OUT-SETUP.exe");
        std::process::exit(2);
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stub = std::fs::read(root.join("target/release/phai-setup.exe")).expect("target/release/phai-setup.exe");
    let exe_path = std::path::Path::new(exe);
    let exe_name = exe_path.file_name().unwrap().to_string_lossy().to_string();
    let runtime_path = std::path::Path::new(runtime);
    let runtime_name = runtime_path.file_name().unwrap().to_string_lossy().to_string();
    let m = phai_pack::Manifest {
        name: name.clone(),
        version: "1.0.0".into(),
        publisher: "Monrak Net".into(),
        exe: exe_name.clone(),
        needs: vec![phai_pack::web_runtime_need(&runtime_name)],
        ..Default::default()
    };
    let files = vec![(exe_name, std::fs::read(exe_path).expect("the program")), (format!("needs/{runtime_name}"), std::fs::read(runtime_path).expect("the runtime's setup"))];
    let setup = phai_pack::pack(&stub, &m, &files);
    std::fs::write(out, &setup).expect("the setup");
    println!("{out}: {} MB", setup.len() >> 20);
}
