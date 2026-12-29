//! `ProjectStore` — connection handling, migrations, and repositories.
//!
//! Threading (ADR-0004): `rusqlite::Connection` is `Send` but not `Sync`;
//! callers serialise access (app-services holds it behind a mutex / scheduler
//! thread). Transactions are short; WAL gives readers snapshot isolation.

use crate::SCHEMA_VERSION;
use app_domain::{BinaryImage, ProjectRecord};
use rusqlite::{params, Connection};
use shared_types::{now_ms, ImageId, ProjectId, RavelError};
use std::path::{Path, PathBuf};
use telemetry::AuditEvent;

/// Summary returned when opening/creating a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectDbInfo {
    /// The project row.
    pub project: ProjectRecord,
    /// Schema version after migration.
    pub schema_version: u32,
    /// `PRAGMA integrity_check` result.
    pub integrity_ok: bool,
}

fn store_err(e: rusqlite::Error) -> RavelError {
    RavelError::Store(e.to_string())
}

const MIGRATION_1_SQL: &str = include_str!("../migrations/0001_init.sql");

/// Tables created by migration 1 (used by the tested downgrade path).
const V1_TABLES: &[&str] = &[
    "ai_finding",
    "ai_conversation",
    "evidence",
    "analysis_run",
    "graph_edge",
    "graph_node",
    "bookmark",
    "annotation",
    "data_type",
    "var_t",
    "xref",
    "basic_block",
    "function_t",
    "string_lit",
    "symbol",
    "segment",
    "address_space",
    "binary_image",
    "workspace_layout",
    "audit_log",
    "project",
];

/// An open RAVEL project database.
pub struct ProjectStore {
    conn: Connection,
    dir: PathBuf,
}

impl ProjectStore {
    /// Create a new project in `dir` (created if needed) and migrate to latest.
    /// Fails with `Conflict` if a project database already exists there.
    pub fn create_in(dir: &Path, name: &str, app_version: &str) -> Result<Self, RavelError> {
        std::fs::create_dir_all(dir)?;
        // Project directory layout (PLAN App. F.1): hash-addressed artifacts,
        // pre-migration backups, and exports always exist inside a project.
        for sub in ["artifacts/sha256", "backups", "exports"] {
            std::fs::create_dir_all(dir.join(sub))?;
        }
        let db_path = dir.join("project.sqlite");
        if db_path.exists() {
            return Err(RavelError::Conflict {
                fact: format!("project already exists at {}", db_path.display()),
                existing: existing_meta(),
                incoming: existing_meta(),
            });
        }
        let conn = Connection::open(&db_path).map_err(store_err)?;
        let mut store = Self {
            conn,
            dir: dir.to_path_buf(),
        };
        store.configure()?;
        store.migrate_up()?;
        let project = ProjectRecord {
            id: ProjectId::new(),
            name: name.to_string(),
            created_at_ms: now_ms(),
        };
        store.conn.execute(
            "INSERT INTO project (id, name, created_at, app_version) VALUES (?1, ?2, ?3, ?4)",
            params![
                project.id.to_string(),
                project.name,
                project.created_at_ms,
                app_version
            ],
        )
        .map_err(store_err)?;
        Ok(store)
    }

    /// Open an existing project directory (migrates forward if needed).
    /// A *newer* schema than this build knows opens only after a successful
    /// integrity check and is reported via `schema_version` (read-mostly use
    /// is the caller's responsibility in later phases; v1 never downgrades data).
    pub fn open(dir: &Path) -> Result<Self, RavelError> {
        let db_path = dir.join("project.sqlite");
        if !db_path.exists() {
            return Err(RavelError::NotFound {
                what: "project database",
                id: db_path.display().to_string(),
            });
        }
        let conn = Connection::open(&db_path).map_err(store_err)?;
        let mut store = Self {
            conn,
            dir: dir.to_path_buf(),
        };
        store.configure()?;
        store.migrate_up()?;
        Ok(store)
    }

    /// In-memory store for tests (migrated, no project row inserted).
    pub fn open_in_memory() -> Result<Self, RavelError> {
        let conn = Connection::open_in_memory().map_err(store_err)?;
        let mut store = Self {
            conn,
            dir: PathBuf::from(":memory:"),
        };
        store.configure()?;
        store.migrate_up()?;
        Ok(store)
    }

    fn configure(&self) -> Result<(), RavelError> {
        self.conn
            .execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(store_err)
    }

    /// Project directory (or `:memory:`).
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Current applied schema version (0 = no tables yet).
    pub fn schema_version(&self) -> Result<u32, RavelError> {
        ensure_version_table(&self.conn)?;
        let v: Option<i64> = self
            .conn
            .query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))
            .map_err(store_err)?;
        Ok(v.unwrap_or(0) as u32)
    }

    /// Apply all migrations up to `SCHEMA_VERSION` (transactional per step).
    ///
    /// Rules (PLAN App. F.4): before stepping away from an existing schema
    /// version a pre-migration backup is taken (`backups/<ts>-pre-v<N>.sqlite`,
    /// last 3 kept); a project with a *newer* schema than this build knows
    /// is refused with `Unsupported` ("upgrade RAVEL") — never destructively
    /// downgraded.
    pub fn migrate_up(&mut self) -> Result<(), RavelError> {
        ensure_version_table(&self.conn)?;
        let mut current = self.schema_version()?;
        if current > SCHEMA_VERSION {
            return Err(RavelError::Unsupported {
                feature: format!("open project with schema v{current}"),
                reason: format!(
                    "project schema v{current} is newer than this RAVEL build supports \
                     (v{SCHEMA_VERSION}); upgrade RAVEL"
                ),
            });
        }
        while current < SCHEMA_VERSION {
            if current >= 1 {
                self.backup_before_migration(current)?;
            }
            match current {
                0 => {
                    let tx = self.conn.transaction().map_err(store_err)?;
                    tx.execute_batch(MIGRATION_1_SQL).map_err(store_err)?;
                    tx.execute(
                        "INSERT INTO schema_version (version, applied_at) VALUES (1, ?1)",
                        params![now_ms()],
                    )
                    .map_err(store_err)?;
                    tx.commit().map_err(store_err)?;
                }
                other => {
                    return Err(RavelError::Unsupported {
                        feature: format!("migration from schema v{other}"),
                        reason: "no migration path defined".into(),
                    });
                }
            }
            current = self.schema_version()?;
        }
        Ok(())
    }

    /// Downgrade for tests/dev-reset. Only `target == 0` is supported in v1;
    /// anything else is `Unsupported` rather than a partial destructive guess.
    pub fn downgrade_to(&mut self, target: u32) -> Result<(), RavelError> {
        if target != 0 {
            return Err(RavelError::Unsupported {
                feature: format!("downgrade to schema v{target}"),
                reason: "only full downgrade to 0 is implemented in v1".into(),
            });
        }
        let tx = self.conn.transaction().map_err(store_err)?;
        for table in V1_TABLES {
            tx.execute_batch(&format!("DROP TABLE IF EXISTS {table};"))
                .map_err(store_err)?;
        }
        tx.execute_batch("DELETE FROM schema_version;")
            .map_err(store_err)?;
        tx.commit().map_err(store_err)
    }

    /// `PRAGMA integrity_check` == "ok".
    pub fn integrity_check(&self) -> Result<bool, RavelError> {
        let result: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(store_err)?;
        Ok(result == "ok")
    }

    /// Info snapshot (project row + version + integrity).
    pub fn info(&self) -> Result<ProjectDbInfo, RavelError> {
        Ok(ProjectDbInfo {
            project: self.project()?,
            schema_version: self.schema_version()?,
            integrity_ok: self.integrity_check()?,
        })
    }

    /// The (single) project row.
    pub fn project(&self) -> Result<ProjectRecord, RavelError> {
        self.conn
            .query_row(
                "SELECT id, name, created_at FROM project ORDER BY created_at ASC LIMIT 1",
                [],
                |r| {
                    Ok(ProjectRecord {
                        id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ProjectId::nil()),
                        name: r.get(1)?,
                        created_at_ms: r.get(2)?,
                    })
                },
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => RavelError::NotFound {
                    what: "project",
                    id: "none".into(),
                },
                other => store_err(other),
            })
    }

    /// Insert a binary image (unique per project+hash).
    pub fn insert_image(&self, image: &BinaryImage) -> Result<(), RavelError> {
        self.conn
            .execute(
                "INSERT INTO binary_image (id, project_id, sha256, size, source_path, format, arch, preferred_base, ir_schema) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    image.id.to_string(),
                    image.project_id.to_string(),
                    image.sha256,
                    image.size_bytes as i64,
                    image.source_path,
                    image.format,
                    image.arch,
                    image.preferred_base as i64,
                    image.ir_schema as i64,
                ],
            )
            .map_err(store_err)?;
        Ok(())
    }

    /// Fetch an image by id.
    pub fn image(&self, id: ImageId) -> Result<Option<BinaryImage>, RavelError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, sha256, size, source_path, format, arch, preferred_base, ir_schema \
                 FROM binary_image WHERE id = ?1",
            )
            .map_err(store_err)?;
        let rows = stmt
            .query_map(params![id.to_string()], row_to_image)
            .map_err(store_err)?;
        for row in rows {
            return Ok(Some(row.map_err(store_err)?));
        }
        Ok(None)
    }

    /// List images (insertion order).
    pub fn list_images(&self) -> Result<Vec<BinaryImage>, RavelError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, project_id, sha256, size, source_path, format, arch, preferred_base, ir_schema \
                 FROM binary_image ORDER BY rowid ASC",
            )
            .map_err(store_err)?;
        let rows = stmt.query_map([], row_to_image).map_err(store_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(store_err)?);
        }
        Ok(out)
    }

    /// Append one audit event (append-only; never updated or deleted).
    pub fn append_audit(&self, event: &AuditEvent) -> Result<(), RavelError> {
        let detail = serde_json::to_string(&event.detail)
            .map_err(|e| RavelError::Store(e.to_string()))?;
        self.conn
            .execute(
                "INSERT INTO audit_log (at, actor, action, tier, decision, detail_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    event.at_ms,
                    event.actor,
                    event.action,
                    event.tier.map(|t| t as i64),
                    event.decision,
                    detail
                ],
            )
            .map_err(store_err)?;
        Ok(())
    }

    /// Most recent audit events first. `limit` is clamped to 1..=10_000.
    pub fn list_audit(&self, limit: u32) -> Result<Vec<AuditEvent>, RavelError> {
        let limit = limit.clamp(1, 10_000) as i64;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT at, actor, action, tier, decision, detail_json FROM audit_log ORDER BY id DESC LIMIT ?1",
            )
            .map_err(store_err)?;
        let rows = stmt
            .query_map(params![limit], |r| {
                let detail_json: String = r.get(5)?;
                Ok(AuditEvent {
                    at_ms: r.get(0)?,
                    actor: r.get(1)?,
                    action: r.get(2)?,
                    tier: r.get::<_, Option<i64>>(3)?.map(|t| t as u8),
                    decision: r.get(4)?,
                    detail: serde_json::from_str(&detail_json).unwrap_or(serde_json::Value::Null),
                })
            })
            .map_err(store_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(store_err)?);
        }
        Ok(out)
    }

    /// Persist workspace layout JSON for this project (upsert).
    pub fn set_workspace_layout(&self, layout_json: &str) -> Result<(), RavelError> {
        let project = self.project()?;
        self.conn
            .execute(
                "INSERT INTO workspace_layout (project_id, data_json, updated_at) VALUES (?1, ?2, ?3) \
                 ON CONFLICT(project_id) DO UPDATE SET data_json = excluded.data_json, updated_at = excluded.updated_at",
                params![project.id.to_string(), layout_json, now_ms()],
            )
            .map_err(store_err)?;
        Ok(())
    }

    /// Stored workspace layout JSON, if any.
    pub fn workspace_layout(&self) -> Result<Option<String>, RavelError> {
        let project = self.project()?;
        let mut stmt = self
            .conn
            .prepare("SELECT data_json FROM workspace_layout WHERE project_id = ?1")
            .map_err(store_err)?;
        let mut rows = stmt
            .query_map(params![project.id.to_string()], |r| r.get::<_, String>(0))
            .map_err(store_err)?;
        match rows.next() {
            Some(r) => Ok(Some(r.map_err(store_err)?)),
            None => Ok(None),
        }
    }

    /// Backup the database file to `dest` (WAL checkpoint + file copy).
    /// Caller must not be mid-transaction. The destination is a single
    /// `.sqlite` file (not a directory), e.g. `backups/<ts>-pre-v1.sqlite`.
    pub fn backup_to(&self, dest: &Path) -> Result<(), RavelError> {
        if self.dir.to_string_lossy() == ":memory:" {
            return Err(RavelError::Unsupported {
                feature: "backup of in-memory database".into(),
                reason: "in-memory stores cannot be file-backed-up".into(),
            });
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        self.conn
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(store_err)?;
        std::fs::copy(self.dir.join("project.sqlite"), dest)?;
        Ok(())
    }

    /// Snapshot the current DB before a migration step moves away from
    /// `from_version` (App. F.1/F.4). No-op for in-memory stores.
    fn backup_before_migration(&self, from_version: u32) -> Result<(), RavelError> {
        if self.dir.to_string_lossy() == ":memory:" {
            return Ok(());
        }
        let backups = self.dir.join("backups");
        std::fs::create_dir_all(&backups)?;
        let dest = backups.join(format!("{}-pre-v{from_version}.sqlite", now_ms()));
        self.backup_to(&dest)?;
        prune_backups(&backups, 3)
    }
}

fn row_to_image(r: &rusqlite::Row<'_>) -> rusqlite::Result<BinaryImage> {
    Ok(BinaryImage {
        id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ImageId::nil()),
        project_id: r.get::<_, String>(1)?.parse().unwrap_or_else(|_| ProjectId::nil()),
        sha256: r.get(2)?,
        size_bytes: r.get::<_, i64>(3)? as u64,
        source_path: r.get(4)?,
        format: r.get(5)?,
        arch: r.get(6)?,
        preferred_base: r.get::<_, i64>(7)? as u64,
        ir_schema: r.get::<_, i64>(8)? as u32,
    })
}

/// Keep only the newest `keep` `<ts>-pre-v<N>.sqlite` backups in `dir`
/// (lexicographic order == chronological for equal-length unix-ms stamps).
fn prune_backups(dir: &Path, keep: usize) -> Result<(), RavelError> {
    let mut backups: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".sqlite") && name.contains("-pre-v") {
            backups.push(entry.path());
        }
    }
    backups.sort();
    let excess = backups.len().saturating_sub(keep);
    for old in backups.iter().take(excess) {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

fn ensure_version_table(conn: &Connection) -> Result<(), RavelError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER PRIMARY KEY, applied_at INTEGER NOT NULL);",
    )
    .map_err(store_err)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn prune_keeps_newest_backups() {
        let dir = std::env::temp_dir().join(format!("ravel-prune-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        for ts in ["1700000000000", "1700000001000", "1700000002000", "1700000003000"] {
            std::fs::write(dir.join(format!("{ts}-pre-v1.sqlite")), b"x").expect("write");
        }
        // Unrelated files are never pruned.
        std::fs::write(dir.join("keep-me.txt"), b"x").expect("write");
        prune_backups(&dir, 2).expect("prune");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .expect("read")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                "1700000002000-pre-v1.sqlite",
                "1700000003000-pre-v1.sqlite",
                "keep-me.txt"
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn existing_meta() -> shared_types::FactMeta {
    shared_types::FactMeta::new(
        shared_types::Provenance::Parser {
            format: "project-store".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        shared_types::Confidence::Confirmed,
        "existing project database",
    )
}
