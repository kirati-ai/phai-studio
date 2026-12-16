//! Parses the given .js files (as scripts; `--module` as modules) and prints, for each, the
//! result and the speed. `cargo run --release --example parse_files -- FILE...`
fn main() {
    let mut module = false;
    let mut total = 0usize;
    let mut total_t = 0f64;
    for a in std::env::args().skip(1) {
        if a == "--module" {
            module = true;
            continue;
        }
        let Ok(bytes) = std::fs::read(&a) else {
            println!("{a}: cannot read");
            continue;
        };
        let src = String::from_utf8_lossy(&bytes);
        let opts = phai_javascript::ParseOptions { max_stack_bytes: 1 << 20, ..Default::default() };
        let t0 = std::time::Instant::now();
        let r = if module {
            phai_javascript::parse_module(&src, &opts)
        } else {
            phai_javascript::parse_script(&src, &opts)
        };
        let dt = t0.elapsed().as_secs_f64();
        total += src.len();
        total_t += dt;
        let name = a.rsplit(['/', '\\']).next().unwrap_or(&a);
        match r {
            Ok(_) => println!("{:<40} ok   {:>8} KB {:>7.1} MB/s", name, src.len() / 1024, src.len() as f64 / 1e6 / dt),
            Err(e) => {
                let (l, c) = e.line_column(&src);
                println!("{:<40} ERR  {} at {}:{}", name, e.message, l, c)
            }
        }
    }
    println!("all: {:.1} MB in {:.3} s, {:.1} MB/s", total as f64 / 1e6, total_t, total as f64 / 1e6 / total_t);
}
