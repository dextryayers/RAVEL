//! Bench harness skeleton (TASK-01.05.003, PLAN §38).
//! Custom harness (no criterion): prints timings; PHASE-13 replaces budgets.
//! Run: `cargo bench -p project-store`

use app_domain::BinaryImage;
use project_store::ProjectStore;
use shared_types::ImageId;
use std::time::Instant;
use telemetry::AuditEvent;

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}

fn main() {
    let dir = std::env::temp_dir().join(format!("ravel-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    let t = Instant::now();
    let store = ProjectStore::create_in(&dir, "bench", env!("CARGO_PKG_VERSION")).expect("create");
    let project = store.project().expect("project");
    println!("create+migrate: {:.2} ms", ms(t));

    let t = Instant::now();
    for i in 0..500u64 {
        let img = BinaryImage::new(
            ImageId::new(),
            project.id,
            format!("{i:064x}"),
            format!("/tmp/bench-{i}.elf"),
            1024 + i,
            "elf",
        )
        .expect("image");
        store.insert_image(&img).expect("insert");
    }
    println!("insert 500 images: {:.2} ms", ms(t));

    let t = Instant::now();
    for _ in 0..500 {
        store
            .append_audit(&AuditEvent::new("bench", "smoke", "ok"))
            .expect("audit");
    }
    println!("append 500 audit rows: {:.2} ms", ms(t));

    let t = Instant::now();
    let n = store.list_images().expect("list").len();
    println!("list {} images: {:.2} ms", n, ms(t));
    assert_eq!(n, 500);

    let _ = std::fs::remove_dir_all(&dir);
    println!("smoke bench OK");
}
