//! Disassembly-throughput smoke (PHASE-03 Performance, PLAN §38):
//! import the ELF fixture once, then time recursive disassembly runs.
//! Run: `cargo bench -p app-core`

use app_core::{AppCore, Config, DisassemblyMode};
use event_system::EventBus;
use std::time::Instant;

fn main() {
    let dir = std::env::temp_dir().join(format!("ravel-disasm-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let core = AppCore::create_project(
        &dir,
        "bench",
        env!("CARGO_PKG_VERSION"),
        Config::default(),
        EventBus::new(16),
    )
    .expect("create project");
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/bin/hello-elf");
    let imported = core.import_binary(&fixture, None).expect("import");
    let image_id = imported[0].image.id;

    let start = Instant::now();
    let mut total_instructions = 0usize;
    for _ in 0..10 {
        let outcome = core
            .disassemble(image_id, DisassemblyMode::Recursive, false)
            .expect("disassemble");
        total_instructions += outcome.instructions.len();
    }
    let elapsed = start.elapsed();
    println!(
        "recursive disasm: 10 runs in {:.2} ms ({} instructions/run avg)",
        elapsed.as_secs_f64() * 1000.0,
        total_instructions / 10
    );

    let start = Instant::now();
    let outcome = core
        .disassemble(image_id, DisassemblyMode::Linear, false)
        .expect("linear");
    println!(
        "linear disasm: 1 run in {:.2} ms ({} instructions)",
        start.elapsed().as_secs_f64() * 1000.0,
        outcome.instructions.len()
    );
    let _ = std::fs::remove_dir_all(&dir);
    println!("disasm bench OK");
}
