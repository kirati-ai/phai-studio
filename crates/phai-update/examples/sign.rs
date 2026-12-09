//! Signs a setup for phai-update's [`download_signed`](phai_update::download_signed):
//! `cargo run -p phai-update --example sign -- <seed file> <X-1.0.1-setup.exe>` writes
//! `<X-1.0.1-setup.exe>.sig` beside it and prints the public key. The seed file holds the maker's
//! 32 secret bytes (64 hex digits); it never goes into git or a release.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [seed_file, setup] = args.as_slice() else {
        eprintln!("usage: sign <seed file> <setup.exe>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(seed_file).unwrap_or_else(|e| panic!("{seed_file}: {e}"));
    let seed = phai_update::key_of_hex(&text).unwrap_or_else(|| panic!("{seed_file}: not 64 hex digits"));
    // a seed of one byte repeated is a failed random source, not a secret
    if seed.iter().all(|b| *b == seed[0]) {
        eprintln!("{seed_file}: not a secret (every byte the same): make it again");
        std::process::exit(2);
    }
    let data = std::fs::read(setup).unwrap_or_else(|e| panic!("{setup}: {e}"));
    let name = std::path::Path::new(setup).file_name().and_then(|n| n.to_str()).expect("a file name");
    let sig = phai_update::sign_hex(&seed, name, &data);
    std::fs::write(format!("{setup}.sig"), format!("{sig}\n")).expect("write the signature");
    println!("signed {name} ({} bytes); public key {}", data.len(), phai_update::public_hex(&seed));
}
