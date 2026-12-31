//! `ProjectStore` — connection handling, migrations, and repositories.
//!
//! Threading (ADR-0004): `rusqlite::Connection` is `Send` but not `Sync`;
//! callers serialise access (app-services holds it behind a mutex / scheduler
//! thread). Transactions are short; WAL gives readers snapshot isolation.

use crate::SCHEMA_VERSION;
use app_domain::{
    AddressSpace, AnnotationRecord, BinaryImage, FunctionRecord, ProjectRecord, SectionRecord,
    StringRecord, SymbolRecord, XrefRecord,
};
use rusqlite::{params, Connection};
use shared_types::{now_ms, FunctionId, ImageId, ProjectId, RavelError, RunId, Rva};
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
const MIGRATION_2_SQL: &str = include_str!("../migrations/0002_entry_rva.sql");
const MIGRATION_3_SQL: &str = include_str!("../migrations/0003_xref_nullable_to.sql");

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
                1 => {
                    // v1 -> v2: binary_image.entry_rva (pre-migration backup
                    // already taken by the loop guard before this step).
                    let tx = self.conn.transaction().map_err(store_err)?;
                    tx.execute_batch(MIGRATION_2_SQL).map_err(store_err)?;
                    tx.execute(
                        "INSERT INTO schema_version (version, applied_at) VALUES (2, ?1)",
                        params![now_ms()],
                    )
                    .map_err(store_err)?;
                    tx.commit().map_err(store_err)?;
                }
                2 => {
                    // v2 -> v3: xref.to_rva nullable for indirect sites.
                    let tx = self.conn.transaction().map_err(store_err)?;
                    tx.execute_batch(MIGRATION_3_SQL).map_err(store_err)?;
                    tx.execute(
                        "INSERT INTO schema_version (version, applied_at) VALUES (3, ?1)",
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
                "INSERT INTO binary_image (id, project_id, sha256, size, source_path, format, arch, preferred_base, ir_schema, entry_rva) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
                    image.entry_rva.map(|r| r.as_u64() as i64),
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
                "SELECT id, project_id, sha256, size, source_path, format, arch, preferred_base, ir_schema, entry_rva \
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
                "SELECT id, project_id, sha256, size, source_path, format, arch, preferred_base, ir_schema, entry_rva \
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

    /// Insert one address space (created at import time, PHASE-02).
    pub fn insert_address_space(&self, space: &AddressSpace) -> Result<(), RavelError> {
        self.conn
            .execute(
                "INSERT INTO address_space (id, image_id, name, base) VALUES (?1, ?2, ?3, ?4)",
                params![
                    space.id.to_string(),
                    space.image_id.to_string(),
                    space.name,
                    space.base as i64
                ],
            )
            .map_err(store_err)?;
        Ok(())
    }

    /// Address spaces of one image (import creates exactly one in PHASE-02).
    pub fn list_address_spaces(
        &self,
        image_id: ImageId,
    ) -> Result<Vec<AddressSpace>, RavelError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, image_id, name, base FROM address_space WHERE image_id = ?1 ORDER BY rowid ASC",
            )
            .map_err(store_err)?;
        let rows = stmt
            .query_map(params![image_id.to_string()], |r| {
                Ok(AddressSpace {
                    id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| {
                        shared_types::AddressSpaceId::nil()
                    }),
                    image_id: r.get::<_, String>(1)?.parse().unwrap_or_else(|_| ImageId::nil()),
                    name: r.get(2)?,
                    base: r.get::<_, i64>(3)? as u64,
                })
            })
            .map_err(store_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(store_err)?);
        }
        Ok(out)
    }

    /// Batch-insert sections for one image (single transaction per chunk).
    pub fn insert_sections(&self, sections: &[SectionRecord]) -> Result<(), RavelError> {
        let mut seq = 0usize;
        for chunk in sections.chunks(5000) {
            let tx = self.conn.unchecked_transaction().map_err(store_err)?;
            for s in chunk {
                // Deterministic id per parse order (stable across reimports
                // of the same bytes; seq disambiguates duplicate names/RVAs).
                let id = format!("sec:{}:{}:{:x}:{}", s.image_id, seq, s.rva.as_u64(), s.name);
                seq += 1;
                tx.execute(
                    "INSERT INTO segment (id, image_id, name, rva, vsize, file_off, file_size, perms, kind) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        id,
                        s.image_id.to_string(),
                        s.name,
                        s.rva.as_u64() as i64,
                        s.vsize as i64,
                        s.file_off as i64,
                        s.file_size as i64,
                        s.perms as i64,
                        s.kind
                    ],
                )
                .map_err(store_err)?;
            }
            tx.commit().map_err(store_err)?;
        }
        Ok(())
    }

    /// Sections of one image, in RVA order.
    pub fn list_sections(&self, image_id: ImageId) -> Result<Vec<SectionRecord>, RavelError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT image_id, name, rva, vsize, file_off, file_size, perms, kind \
                 FROM segment WHERE image_id = ?1 ORDER BY rva ASC",
            )
            .map_err(store_err)?;
        let rows = stmt
            .query_map(params![image_id.to_string()], |r| {
                Ok(SectionRecord {
                    image_id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ImageId::nil()),
                    name: r.get(1)?,
                    rva: Rva(r.get::<_, i64>(2)? as u64),
                    vsize: r.get::<_, i64>(3)? as u64,
                    file_off: r.get::<_, i64>(4)? as u64,
                    file_size: r.get::<_, i64>(5)? as u64,
                    perms: r.get::<_, i64>(6)? as u8,
                    kind: r.get(7)?,
                })
            })
            .map_err(store_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(store_err)?);
        }
        Ok(out)
    }

    /// Batch-insert symbols. The full `FactMeta` is stored as JSON in the
    /// `provenance` column (the v1 schema has no rationale column; this
    /// keeps provenance+confidence+rationale lossless, App. F.2).
    pub fn insert_symbols(&self, symbols: &[SymbolRecord]) -> Result<(), RavelError> {
        for chunk in symbols.chunks(5000) {
            let tx = self.conn.unchecked_transaction().map_err(store_err)?;
            for sym in chunk {
                let meta_json = serde_json::to_string(&sym.meta)
                    .map_err(|e| RavelError::Store(e.to_string()))?;
                tx.execute(
                    "INSERT INTO symbol (id, image_id, rva, name, demangled, kind, binding, provenance, confidence) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        uuid::Uuid::new_v4().to_string(),
                        sym.image_id.to_string(),
                        sym.rva.map(|r| r.as_u64() as i64),
                        sym.name,
                        sym.demangled,
                        sym.kind,
                        sym.binding,
                        meta_json,
                        confidence_str(sym.meta.confidence),
                    ],
                )
                .map_err(store_err)?;
            }
            tx.commit().map_err(store_err)?;
        }
        Ok(())
    }

    /// Symbols of one image (bounded page; `offset` for cursor-style paging
    /// by the service layer, ordered by rowid = insertion order).
    pub fn list_symbols(
        &self,
        image_id: ImageId,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<SymbolRecord>, RavelError> {
        let limit = limit.clamp(1, 10_000) as i64;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT image_id, rva, name, demangled, kind, binding, provenance \
                 FROM symbol WHERE image_id = ?1 ORDER BY rowid ASC LIMIT ?2 OFFSET ?3",
            )
            .map_err(store_err)?;
        let rows = stmt
            .query_map(params![image_id.to_string(), limit, offset as i64], |r| {
                let meta_json: String = r.get(6)?;
                let meta = serde_json::from_str(&meta_json).unwrap_or_else(|_| {
                    shared_types::FactMeta::new(
                        shared_types::Provenance::Parser {
                            format: "project-store".into(),
                            version: env!("CARGO_PKG_VERSION").into(),
                        },
                        shared_types::Confidence::Unknown,
                        "symbol metadata unavailable (legacy row)",
                    )
                });
                Ok(SymbolRecord {
                    image_id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ImageId::nil()),
                    rva: r.get::<_, Option<i64>>(1)?.map(|v| Rva(v as u64)),
                    name: r.get(2)?,
                    demangled: r.get(3)?,
                    kind: r.get(4)?,
                    binding: r.get(5)?,
                    meta,
                })
            })
            .map_err(store_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(store_err)?);
        }
        Ok(out)
    }

    /// Batch-insert extracted strings.
    pub fn insert_strings(&self, strings: &[StringRecord]) -> Result<(), RavelError> {
        let mut seq = 0usize;
        for chunk in strings.chunks(5000) {
            let tx = self.conn.unchecked_transaction().map_err(store_err)?;
            for s in chunk {
                // ASCII and UTF-16 scans can legitimately produce distinct
                // strings at the same RVA+len; seq keeps ids unique.
                let id = format!("str:{}:{}:{:x}:{}", s.image_id, seq, s.rva.as_u64(), s.len);
                seq += 1;
                tx.execute(
                    "INSERT INTO string_lit (id, image_id, rva, len, encoding, text, entropy) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        id,
                        s.image_id.to_string(),
                        s.rva.as_u64() as i64,
                        s.len as i64,
                        s.encoding,
                        s.text,
                        s.entropy as f64
                    ],
                )
                .map_err(store_err)?;
            }
            tx.commit().map_err(store_err)?;
        }
        Ok(())
    }

    /// Strings of one image (bounded page, RVA order).
    pub fn list_strings(
        &self,
        image_id: ImageId,
        limit: u32,
        offset: u32,
    ) -> Result<Vec<StringRecord>, RavelError> {
        let limit = limit.clamp(1, 10_000) as i64;
        let mut stmt = self
            .conn
            .prepare(
                "SELECT image_id, rva, len, encoding, text, entropy FROM string_lit \
                 WHERE image_id = ?1 ORDER BY rva ASC, rowid ASC LIMIT ?2 OFFSET ?3",
            )
            .map_err(store_err)?;
        let rows = stmt
            .query_map(params![image_id.to_string(), limit, offset as i64], |r| {
                Ok(StringRecord {
                    image_id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ImageId::nil()),
                    rva: Rva(r.get::<_, i64>(1)? as u64),
                    len: r.get::<_, i64>(2)? as u64,
                    encoding: r.get(3)?,
                    text: r.get(4)?,
                    entropy: r.get::<_, f64>(5)? as f32,
                })
            })
            .map_err(store_err)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(store_err)?);
        }
        Ok(out)
    }

    /// Row count helper for honest `truncated` flags in service DTOs.
    pub fn count_for_image(&self, table: &str, image_id: ImageId) -> Result<u64, RavelError> {
        // Table names are internal constants only — never caller input.
        let sql = match table {
            "segment" => "SELECT COUNT(*) FROM segment WHERE image_id = ?1",
            "symbol" => "SELECT COUNT(*) FROM symbol WHERE image_id = ?1",
            "string_lit" => "SELECT COUNT(*) FROM string_lit WHERE image_id = ?1",
            "function_t" => "SELECT COUNT(*) FROM function_t WHERE image_id = ?1",
            "annotation" => "SELECT COUNT(*) FROM annotation WHERE image_id = ?1",
            "xref" => "SELECT COUNT(*) FROM xref WHERE image_id = ?1",
            other => {
                return Err(RavelError::Internal {
                    bug: format!("count_for_image: unknown table {other:?}"),
                })
            }
        };
        let n: i64 = self
            .conn
            .query_row(sql, params![image_id.to_string()], |r| r.get(0))
            .map_err(store_err)?;
        Ok(n as u64)
    }

    /// Record the start of an analysis run (PHASE-03 disassembly runs).
    pub fn insert_run(&self, run: &AnalysisRunRecord) -> Result<(), RavelError> {
        self.conn
            .execute(
                "INSERT INTO analysis_run (id, image_id, pass, pass_version, status, started_at, finished_at, stats_json) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    run.id.to_string(),
                    run.image_id.to_string(),
                    run.pass,
                    run.pass_version as i64,
                    run.status,
                    run.started_at_ms,
                    run.finished_at_ms,
                    run.stats_json
                ],
            )
            .map_err(store_err)?;
        Ok(())
    }

    /// Mark a run finished (status + optional stats JSON). Versioned rows:
    /// results of a run are never rewritten in place (App. F.2).
    pub fn finish_run(&self, run: &AnalysisRunRecord) -> Result<(), RavelError> {
        self.conn
            .execute(
                "UPDATE analysis_run SET status = ?1, finished_at = ?2, stats_json = ?3 WHERE id = ?4",
                params![
                    run.status,
                    run.finished_at_ms,
                    run.stats_json,
                    run.id.to_string()
                ],
            )
            .map_err(store_err)?;
        Ok(())
    }

    /// Batch-insert function records produced by one run.
    pub fn insert_functions(&self, functions: &[FunctionRecord]) -> Result<(), RavelError> {
        for chunk in functions.chunks(5000) {
            let tx = self.conn.unchecked_transaction().map_err(store_err)?;
            for f in chunk {
                tx.execute(
                    "INSERT INTO function_t (id, image_id, entry_rva, end_rva, name, display_name, confidence, rationale, run_id, supersedes, signature_json) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
                    params![
                        f.id.to_string(),
                        f.image_id.to_string(),
                        f.entry_rva.as_u64() as i64,
                        f.end_rva.map(|r| r.as_u64() as i64),
                        f.name,
                        f.name,
                        confidence_str(f.confidence),
                        f.rationale,
                        f.run_id.map(|r| r.to_string()),
                        f.supersedes.map(|s| s.to_string()),
                    ],
                )
                .map_err(store_err)?;
            }
            tx.commit().map_err(store_err)?;
        }
        Ok(())
    }

    /// Functions of one image (optionally restricted to one run), RVA order.
    pub fn list_functions(
        &self,
        image_id: ImageId,
        run_id: Option<RunId>,
    ) -> Result<Vec<FunctionRecord>, RavelError> {
        let sql = match run_id {
            Some(_) => {
                "SELECT id, entry_rva, end_rva, name, confidence, rationale, run_id, supersedes \
                 FROM function_t WHERE image_id = ?1 AND run_id = ?2 ORDER BY entry_rva ASC"
            }
            None => {
                "SELECT id, entry_rva, end_rva, name, confidence, rationale, run_id, supersedes \
                 FROM function_t WHERE image_id = ?1 ORDER BY entry_rva ASC"
            }
        };
        let mut stmt = self.conn.prepare(sql).map_err(store_err)?;
        let mut out = Vec::new();
        match run_id {
            Some(r) => {
                let rows = stmt
                    .query_map(params![image_id.to_string(), r.to_string()], |row| {
                        row_to_function(row, image_id)
                    })
                    .map_err(store_err)?;
                for row in rows {
                    out.push(row.map_err(store_err)?);
                }
            }
            None => {
                let rows = stmt
                    .query_map(params![image_id.to_string()], |row| {
                        row_to_function(row, image_id)
                    })
                    .map_err(store_err)?;
                for row in rows {
                    out.push(row.map_err(store_err)?);
                }
            }
        }
        Ok(out)
    }

    /// Batch-insert basic blocks that belong to persisted functions.
    /// Insert analyst annotations for one image (ids generated in order).
    pub fn insert_annotations(
        &self,
        annotations: &[AnnotationRecord],
    ) -> Result<(), RavelError> {
        if annotations.is_empty() {
            return Ok(());
        }
        let mut seq: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM annotation WHERE image_id = ?1",
                params![annotations[0].image_id.to_string()],
                |r| r.get(0),
            )
            .map_err(store_err)?;
        let tx = self.conn.unchecked_transaction().map_err(store_err)?;
        for annotation in annotations {
            seq += 1;
            let id = format!(
                "ann:{}:{:x}:{}:{}",
                annotation.image_id,
                annotation.rva.as_u64(),
                annotation.kind,
                seq
            );
            tx.execute(
                "INSERT INTO annotation (id, image_id, rva, kind, body, actor, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    annotation.image_id.to_string(),
                    annotation.rva.as_u64() as i64,
                    annotation.kind,
                    annotation.body,
                    annotation.actor,
                    annotation.created_at_ms,
                    annotation.created_at_ms
                ],
            )
            .map_err(store_err)?;
        }
        tx.commit().map_err(store_err)?;
        Ok(())
    }

    /// Annotations of one image, optionally filtered to one RVA (bounded).
    pub fn list_annotations(
        &self,
        image_id: ImageId,
        rva: Option<Rva>,
        limit: u32,
    ) -> Result<Vec<AnnotationRecord>, RavelError> {
        let limit = limit.clamp(1, 1000) as i64;
        let sql = match rva {
            Some(_) => {
                "SELECT image_id, rva, kind, body, actor, created_at FROM annotation \
                 WHERE image_id = ?1 AND rva = ?2 ORDER BY created_at ASC, rowid ASC LIMIT ?3"
            }
            None => {
                "SELECT image_id, rva, kind, body, actor, created_at FROM annotation \
                 WHERE image_id = ?1 ORDER BY created_at ASC, rowid ASC LIMIT ?2"
            }
        };
        let mut stmt = self.conn.prepare(sql).map_err(store_err)?;
        match rva {
            Some(value) => {
                let rows = stmt
                    .query_map(params![image_id.to_string(), value.as_u64() as i64, limit], |r| {
                        Ok(AnnotationRecord {
                            image_id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ImageId::nil()),
                            rva: Rva(r.get::<_, i64>(1)? as u64),
                            kind: r.get(2)?,
                            body: r.get(3)?,
                            actor: r.get(4)?,
                            created_at_ms: r.get::<_, i64>(5)?,
                        })
                    })
                    .map_err(store_err)?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row.map_err(store_err)?);
                }
                Ok(out)
            }
            None => {
                let rows = stmt
                    .query_map(params![image_id.to_string(), limit], |r| {
                        Ok(AnnotationRecord {
                            image_id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| ImageId::nil()),
                            rva: Rva(r.get::<_, i64>(1)? as u64),
                            kind: r.get(2)?,
                            body: r.get(3)?,
                            actor: r.get(4)?,
                            created_at_ms: r.get::<_, i64>(5)?,
                        })
                    })
                    .map_err(store_err)?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row.map_err(store_err)?);
                }
                Ok(out)
            }
        }
    }

    /// Replace the xref snapshot for each image in the batch (latest run wins).
    pub fn insert_xrefs(&self, xrefs: &[XrefRecord]) -> Result<(), RavelError> {
        if xrefs.is_empty() {
            return Ok(());
        }
        let tx = self.conn.unchecked_transaction().map_err(store_err)?;
        let mut images: Vec<String> = Vec::new();
        for xref in xrefs {
            let key = xref.image_id.to_string();
            if !images.contains(&key) {
                tx.execute(
                    "DELETE FROM xref WHERE image_id = ?1",
                    params![key.clone()],
                )
                .map_err(store_err)?;
                images.push(key);
            }
        }
        let mut seq = 0usize;
        for xref in xrefs {
            seq += 1;
            let id = format!(
                "xref:{}:{}:{:x}:{:x}:{}",
                xref.image_id,
                seq,
                xref.from_rva.as_u64(),
                xref.to_rva.map_or(0, |v| v.as_u64()),
                xref.kind
            );
            let meta_json = serde_json::to_string(&xref.meta).unwrap_or_default();
            tx.execute(
                "INSERT INTO xref (id, image_id, from_rva, to_rva, kind, provenance, confidence, rationale) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    xref.image_id.to_string(),
                    xref.from_rva.as_u64() as i64,
                    xref.to_rva.map(|v| v.as_u64() as i64),
                    xref.kind,
                    meta_json,
                    format!("{:?}", xref.meta.confidence),
                    xref.meta.rationale
                ],
            )
            .map_err(store_err)?;
        }
        tx.commit().map_err(store_err)?;
        Ok(())
    }

    /// Xrefs of one image, optionally filtered to one target RVA (bounded).
    pub fn list_xrefs(
        &self,
        image_id: ImageId,
        to_rva: Option<Rva>,
        limit: u32,
    ) -> Result<Vec<XrefRecord>, RavelError> {
        let limit = limit.clamp(1, 5000) as i64;
        let sql = match to_rva {
            Some(_) => {
                "SELECT from_rva, to_rva, kind, provenance FROM xref \
                 WHERE image_id = ?1 AND to_rva = ?2 ORDER BY from_rva ASC, rowid ASC LIMIT ?3"
            }
            None => {
                "SELECT from_rva, to_rva, kind, provenance FROM xref \
                 WHERE image_id = ?1 ORDER BY from_rva ASC, rowid ASC LIMIT ?2"
            }
        };
        let mut stmt = self.conn.prepare(sql).map_err(store_err)?;
        let map_row = |r: &rusqlite::Row<'_>| -> Result<(u64, Option<u64>, String, String), rusqlite::Error> {
            Ok((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, Option<i64>>(1)?.map(|v| v as u64),
                r.get(2)?,
                r.get(3)?,
            ))
        };
        let mut tuples: Vec<(u64, Option<u64>, String, String)> = Vec::new();
        match to_rva {
            Some(value) => {
                let rows = stmt
                    .query_map(
                        params![image_id.to_string(), value.as_u64() as i64, limit],
                        map_row,
                    )
                    .map_err(store_err)?;
                for row in rows {
                    tuples.push(row.map_err(store_err)?);
                }
            }
            None => {
                let rows = stmt
                    .query_map(params![image_id.to_string(), limit], map_row)
                    .map_err(store_err)?;
                for row in rows {
                    tuples.push(row.map_err(store_err)?);
                }
            }
        }
        let mut out = Vec::new();
        for (from, to, kind, meta_json) in tuples {
            let Ok(meta) = serde_json::from_str::<shared_types::FactMeta>(&meta_json) else {
                continue;
            };
            out.push(XrefRecord {
                image_id,
                from_rva: Rva(from),
                to_rva: to.map(Rva),
                kind,
                meta,
            });
        }
        Ok(out)
    }

    /// Insert basic blocks belonging to persisted functions.
    pub fn insert_blocks(&self, blocks: &[BasicBlockInsert]) -> Result<(), RavelError> {
        for chunk in blocks.chunks(5000) {
            let tx = self.conn.unchecked_transaction().map_err(store_err)?;
            for b in chunk {
                let id = format!("blk:{}:{:x}", b.function_id, b.start_rva.as_u64());
                tx.execute(
                    "INSERT INTO basic_block (id, function_id, start_rva, end_rva) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        id,
                        b.function_id.to_string(),
                        b.start_rva.as_u64() as i64,
                        b.end_rva.as_u64() as i64
                    ],
                )
                .map_err(store_err)?;
            }
            tx.commit().map_err(store_err)?;
        }
        Ok(())
    }
}

/// One `analysis_run` row (store-owned record, like `ProjectDbInfo`).
#[derive(Clone, Debug, PartialEq)]
pub struct AnalysisRunRecord {
    /// Run id.
    pub id: RunId,
    /// Image analysed.
    pub image_id: ImageId,
    /// Pass name (e.g. `disassemble-linear`).
    pub pass: String,
    /// Pass version (bumps on behaviour change).
    pub pass_version: u32,
    /// Status label (`running`, `done`, `failed`, `cancelled`).
    pub status: String,
    /// Start time (unix ms).
    pub started_at_ms: i64,
    /// Finish time (unix ms), when done.
    pub finished_at_ms: Option<i64>,
    /// Optional stats JSON written at finish.
    pub stats_json: Option<String>,
}

/// One basic-block row to insert under a persisted function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BasicBlockInsert {
    /// Owning function.
    pub function_id: FunctionId,
    /// First instruction RVA.
    pub start_rva: Rva,
    /// End RVA (exclusive).
    pub end_rva: Rva,
}

fn confidence_str(c: shared_types::Confidence) -> &'static str {
    match c {
        shared_types::Confidence::Confirmed => "confirmed",
        shared_types::Confidence::High => "high",
        shared_types::Confidence::Medium => "medium",
        shared_types::Confidence::Low => "low",
        shared_types::Confidence::Unknown => "unknown",
    }
}

fn parse_confidence(s: &str) -> shared_types::Confidence {
    match s {
        "confirmed" => shared_types::Confidence::Confirmed,
        "high" => shared_types::Confidence::High,
        "medium" => shared_types::Confidence::Medium,
        "low" => shared_types::Confidence::Low,
        _ => shared_types::Confidence::Unknown,
    }
}

fn row_to_function(r: &rusqlite::Row<'_>, image_id: ImageId) -> rusqlite::Result<FunctionRecord> {
    Ok(FunctionRecord {
        id: r.get::<_, String>(0)?.parse().unwrap_or_else(|_| FunctionId::nil()),
        image_id,
        entry_rva: Rva(r.get::<_, i64>(1)? as u64),
        end_rva: r.get::<_, Option<i64>>(2)?.map(|v| Rva(v as u64)),
        name: r.get(3)?,
        confidence: parse_confidence(&r.get::<_, String>(4)?),
        rationale: r.get(5)?,
        run_id: r
            .get::<_, Option<String>>(6)?
            .map(|s| s.parse::<RunId>().unwrap_or_else(|_| RunId::nil())),
        supersedes: r
            .get::<_, Option<String>>(7)?
            .map(|s| s.parse::<FunctionId>().unwrap_or_else(|_| FunctionId::nil())),
    })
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
        entry_rva: r.get::<_, Option<i64>>(9)?.map(|v| Rva(v as u64)),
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
