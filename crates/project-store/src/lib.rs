//! RAVEL `project-store` — SQLite project persistence (PLAN §31, App. F).
//!
//! One project = one directory: `project.sqlite` (+ WAL sidecars while open),
//! `artifacts/`, `backups/`. Raw target binaries are referenced by hash — never
//! copied wholesale into SQLite. ADR-0004: rusqlite (bundled), single-writer.

/// Store implementation (connection, migrations, repositories).
pub mod store;

/// Latest schema version this build can migrate to.
pub const SCHEMA_VERSION: u32 = 3;

pub use store::{AnalysisRunRecord, BasicBlockInsert, ProjectDbInfo, ProjectStore};
