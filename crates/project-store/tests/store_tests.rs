//! Integration tests for project-store (TASK-01.03.002/003 acceptance):
//! migrate up/down, project round-trip, audit append/list, layout, backup.

use app_domain::BinaryImage;
use project_store::ProjectStore;
use shared_types::{ImageId, ProjectId};
use std::path::PathBuf;
use telemetry::AuditEvent;

fn temp_project_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("ravel-store-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

#[test]
fn create_migrate_and_roundtrip() {
    let dir = temp_project_dir("create");
    let store = ProjectStore::create_in(&dir, "demo project", "0.1.0").expect("create");
    assert_eq!(store.schema_version().expect("version"), 1);
    let info = store.info().expect("info");
    assert_eq!(info.project.name, "demo project");
    assert_eq!(info.schema_version, 1);
    assert!(info.integrity_ok);

    // Re-create in same dir is a Conflict, not a silent overwrite.
    assert!(ProjectStore::create_in(&dir, "again", "0.1.0").is_err());

    // Reopen works and sees the same project.
    drop(store);
    let reopened = ProjectStore::open(&dir).expect("reopen");
    assert_eq!(reopened.project().expect("project").name, "demo project");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn image_roundtrip_and_uniqueness() {
    let dir = temp_project_dir("image");
    let store = ProjectStore::create_in(&dir, "imgs", "0.1.0").expect("create");
    let project = store.project().expect("project");
    let img = BinaryImage::new(
        ImageId::new(),
        project.id,
        "a".repeat(64),
        "/tmp/sample.elf",
        4096,
        "elf",
    )
    .expect("image");
    store.insert_image(&img).expect("insert");
    let got = store.image(img.id).expect("fetch").expect("some");
    assert_eq!(got.sha256, img.sha256);
    assert_eq!(got.format, "elf");
    assert_eq!(store.list_images().expect("list").len(), 1);
    // Same project+hash violates UNIQUE(project_id, sha256).
    let dup = BinaryImage::new(
        ImageId::new(),
        ProjectId::from_uuid(project.id.as_uuid()),
        "a".repeat(64),
        "/tmp/other",
        1,
        "elf",
    )
    .expect("dup image");
    assert!(store.insert_image(&dup).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn audit_and_layout_roundtrip() {
    let dir = temp_project_dir("audit");
    let store = ProjectStore::create_in(&dir, "audited", "0.1.0").expect("create");
    store
        .append_audit(&AuditEvent::new("analyst", "project.create", "ok").with_tier(2))
        .expect("audit 1");
    store
        .append_audit(&AuditEvent::new("mcp:opencode", "function.get", "allow"))
        .expect("audit 2");
    let rows = store.list_audit(10).expect("list");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].action, "function.get"); // newest first
    assert_eq!(rows[1].tier, Some(2));

    assert_eq!(store.workspace_layout().expect("layout"), None);
    store
        .set_workspace_layout(r#"{"main":[["assembly"]]}"#)
        .expect("set layout");
    assert_eq!(
        store.workspace_layout().expect("get layout").as_deref(),
        Some(r#"{"main":[["assembly"]]}"#)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn downgrade_then_upgrade_again() {
    let mut store = ProjectStore::open_in_memory().expect("memory store");
    assert_eq!(store.schema_version().expect("v"), 1);
    store.downgrade_to(0).expect("downgrade");
    assert_eq!(store.schema_version().expect("v0"), 0);
    store.migrate_up().expect("upgrade again");
    assert_eq!(store.schema_version().expect("v1"), 1);
    // Unsupported partial downgrade is refused, not guessed.
    assert!(store.downgrade_to(7).is_err());
}

#[test]
fn create_makes_project_directory_layout() {
    let dir = temp_project_dir("layout");
    let _store = ProjectStore::create_in(&dir, "layout", "0.1.0").expect("create");
    // PLAN App. F.1: artifacts/sha256/<aa>/<hash>.bin, backups/, exports/.
    assert!(dir.join("artifacts").join("sha256").is_dir());
    assert!(dir.join("backups").is_dir());
    assert!(dir.join("exports").is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn newer_schema_is_refused_not_downgraded() {
    let dir = temp_project_dir("newer");
    let store = ProjectStore::create_in(&dir, "newer", "0.1.0").expect("create");
    drop(store);
    // Simulate a project written by a future RAVEL build (schema v99).
    let conn = rusqlite::Connection::open(dir.join("project.sqlite")).expect("raw open");
    conn.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (99, 0)",
        [],
    )
    .expect("bump version");
    drop(conn);
    let err = match ProjectStore::open(&dir) {
        Ok(_) => panic!("newer schema must be refused"),
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(msg.contains("newer"), "{msg}");
    assert!(msg.contains("upgrade RAVEL"), "{msg}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn partial_schema_state_fails_typed_not_panic() {
    let dir = temp_project_dir("partial");
    let store = ProjectStore::create_in(&dir, "partial", "0.1.0").expect("create");
    drop(store);
    // Tables exist but version bookkeeping was lost (corrupt/partial state):
    // migration must fail with a typed error and leave data untouched.
    let conn = rusqlite::Connection::open(dir.join("project.sqlite")).expect("raw open");
    conn.execute("DELETE FROM schema_version", []).expect("clear versions");
    drop(conn);
    assert!(ProjectStore::open(&dir).is_err());
    // The project row survived the failed open (no destructive repair).
    let conn = rusqlite::Connection::open(dir.join("project.sqlite")).expect("raw reopen");
    let name: String = conn
        .query_row("SELECT name FROM project LIMIT 1", [], |r| r.get(0))
        .expect("project row intact");
    assert_eq!(name, "partial");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn backup_is_a_valid_database() {
    let dir = temp_project_dir("backup");
    let store = ProjectStore::create_in(&dir, "backup-me", "0.1.0").expect("create");
    let dest = dir.join("backups").join("manual.sqlite");
    store.backup_to(&dest).expect("backup");
    let bytes = std::fs::read(&dest).expect("read backup");
    assert!(bytes.starts_with(b"SQLite format 3"), "backup header");
    // The backup opens as a project in its own right.
    let bdir = temp_project_dir("backup-open");
    std::fs::create_dir_all(&bdir).expect("mkdir");
    std::fs::copy(&dest, bdir.join("project.sqlite")).expect("copy");
    let reopened = ProjectStore::open(&bdir).expect("open backup");
    assert_eq!(reopened.project().expect("name").name, "backup-me");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&bdir);
}
