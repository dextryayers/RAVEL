//! Parse-throughput smoke (PHASE-02 Performance, PLAN §38).
//! Custom harness: prints timings for N loads of each fixture.
//! Run: `cargo bench -p binary-loader`

use binary_loader::load_bytes;
use shared_types::{Limits, ProjectId};
use std::time::Instant;

fn fixture(name: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/bin")
        .join(name);
    std::fs::read(path).expect("fixture")
}

fn bench(name: &str, iterations: usize) {
    let bytes = fixture(name);
    let limits = Limits::default();
    let start = Instant::now();
    let mut total_symbols = 0usize;
    for _ in 0..iterations {
        let loaded = load_bytes(&bytes, name, ProjectId::new(), &limits, None).expect("load");
        total_symbols += loaded[0].parsed.symbols.len();
    }
    let elapsed = start.elapsed();
    let mb = (bytes.len() as f64 * iterations as f64) / 1_048_576.0;
    println!(
        "{name}: {iterations} loads in {:.2} ms ({:.1} MiB/s, {} symbols/load)",
        elapsed.as_secs_f64() * 1000.0,
        mb / elapsed.as_secs_f64().max(f64::MIN_POSITIVE),
        total_symbols / iterations
    );
}

fn main() {
    bench("hello-elf", 50);
    bench("hello-elf-stripped", 50);
    bench("hello-pe.exe", 50);
    bench("hello-mach-o.o", 50);
    println!("parse bench OK");
}
