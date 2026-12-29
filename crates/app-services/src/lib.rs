//! RAVEL `app-services` — the facade every adapter talks to (Tauri commands
//! PHASE-01, MCP server PHASE-08, AI tools PHASE-09, scripting PHASE-12).
//!
//! Responsibilities: DTOs, request validation, `RavelError → ApiError` wire
//! mapping, and audit logging of mutating actions. No Tauri types here — the
//! desktop shell is a thin translation layer over these methods.

use app_core::{AppCore, Config};
use event_system::EventBus;
use serde::{Deserialize, Serialize};
use shared_types::{ApiError, RavelError};
use std::path::Path;
use telemetry::AuditEvent;

/// Wire/IPC contract version (bump on DTO breaking changes).
pub const API_VERSION: u32 = 1;

/// Response to the `ping` command (liveness + versions, no project needed).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PingResponse {
    /// Contract version.
    pub api_version: u32,
    /// Application version.
    pub app_version: String,
    /// Project schema version, when a project is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema_version: Option<u32>,
    /// Whether a project currently open in this session.
    pub project_open: bool,
}

/// Request to create a project in a directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    /// Target directory (created if missing; must not already hold a project).
    pub dir: String,
    /// Project display name.
    pub name: String,
}

/// Request to open an existing project directory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenProjectRequest {
    /// Directory containing `project.sqlite`.
    pub dir: String,
}

/// Project DTO returned to UI/MCP callers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDto {
    /// Project id (UUID string).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Creation time (unix ms).
    pub created_at_ms: i64,
    /// Schema version after migration.
    pub schema_version: u32,
    /// Integrity check result at open time.
    pub integrity_ok: bool,
    /// Project directory path (analyst-chosen; display only).
    pub dir: String,
}

/// Service facade holding the optional open core. Not `Sync` by itself —
/// adapters serialise access (Tauri `Mutex<AppServices>`).
pub struct AppServices {
    core: Option<AppCore>,
}

impl Default for AppServices {
    fn default() -> Self {
        Self::new()
    }
}

impl AppServices {
    /// Empty services (no project open).
    pub fn new() -> Self {
        Self { core: None }
    }

    /// Liveness/version probe used by the shell on startup.
    pub fn ping(&self) -> PingResponse {
        let (schema_version, project_open) = match &self.core {
            Some(core) => (core.info().ok().map(|i| i.schema_version), true),
            None => (None, false),
        };
        PingResponse {
            api_version: API_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            schema_version,
            project_open,
        }
    }

    /// Create a project and make it current. Audited (tier 2, project-modify).
    pub fn create_project(&mut self, req: CreateProjectRequest) -> Result<ProjectDto, ApiError> {
        let dir = req.dir.trim();
        let name = req.name.trim();
        if dir.is_empty() {
            return Err(bad_request("dir must be non-empty"));
        }
        if name.is_empty() {
            return Err(bad_request("name must be non-empty"));
        }
        let core = AppCore::create_project(
            Path::new(dir),
            name,
            env!("CARGO_PKG_VERSION"),
            Config::default(),
            EventBus::default(),
        )
        .map_err(ApiError::from)?;
        let dto = dto_of(&core)?;
        let _ = core.record_audit(
            &AuditEvent::new("analyst", "project.create", "ok").with_tier(2),
        );
        self.core = Some(core);
        Ok(dto)
    }

    /// Open an existing project and make it current. Audited (tier 0 read-open
    /// of an analyst-chosen path still records an audit row).
    pub fn open_project(&mut self, req: OpenProjectRequest) -> Result<ProjectDto, ApiError> {
        let dir = req.dir.trim();
        if dir.is_empty() {
            return Err(bad_request("dir must be non-empty"));
        }
        let core = AppCore::open_project(Path::new(dir), Config::default(), EventBus::default())
            .map_err(ApiError::from)?;
        let dto = dto_of(&core)?;
        let _ = core.record_audit(
            &AuditEvent::new("analyst", "project.open", "ok").with_tier(0),
        );
        self.core = Some(core);
        Ok(dto)
    }

    /// Current project DTO, or `NOT_FOUND` when none is open.
    pub fn current_project(&self) -> Result<ProjectDto, ApiError> {
        match &self.core {
            Some(core) => dto_of(core),
            None => Err(ApiError::from(RavelError::NotFound {
                what: "open project",
                id: "none".into(),
            })),
        }
    }

    /// Close the current project (if any). Returns whether one was open.
    pub fn close_project(&mut self) -> bool {
        self.core.take().is_some()
    }

    /// Whether a project is open.
    pub fn has_project(&self) -> bool {
        self.core.is_some()
    }

    /// Access the core (same-crate adapters/tests; not part of the wire surface).
    pub(crate) fn core(&self) -> Option<&AppCore> {
        self.core.as_ref()
    }
}

fn dto_of(core: &AppCore) -> Result<ProjectDto, ApiError> {
    let info = core.info().map_err(ApiError::from)?;
    Ok(ProjectDto {
        id: info.project.id.to_string(),
        name: info.project.name,
        created_at_ms: info.project.created_at_ms,
        schema_version: info.schema_version,
        integrity_ok: info.integrity_ok,
        dir: core.store().dir().to_string_lossy().into_owned(),
    })
}

fn bad_request(msg: &str) -> ApiError {
    ApiError::from(RavelError::Parse {
        kind: "request".into(),
        offset: None,
        msg: msg.to_string(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("ravel-services-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn ping_without_project() {
        let svc = AppServices::new();
        let p = svc.ping();
        assert_eq!(p.api_version, API_VERSION);
        assert!(!p.project_open);
        assert_eq!(p.schema_version, None);
        assert!(svc.current_project().is_err());
    }

    #[test]
    fn create_open_close_flow() {
        let dir = temp_dir("flow");
        let mut svc = AppServices::new();
        let dto = svc
            .create_project(CreateProjectRequest {
                dir: dir.to_string_lossy().into_owned(),
                name: "svc-demo".into(),
            })
            .expect("create");
        assert_eq!(dto.name, "svc-demo");
        assert_eq!(dto.schema_version, 1);
        assert!(dto.integrity_ok);
        assert!(svc.has_project());
        assert_eq!(svc.current_project().expect("current").id, dto.id);
        // Audit row recorded by create.
        let core = svc.core().expect("core");
        assert_eq!(core.store().list_audit(5).expect("audit").len(), 1);

        assert!(svc.close_project());
        assert!(!svc.close_project());

        let dto2 = svc
            .open_project(OpenProjectRequest {
                dir: dir.to_string_lossy().into_owned(),
            })
            .expect("reopen");
        assert_eq!(dto2.id, dto.id);
        let ping = svc.ping();
        assert!(ping.project_open);
        assert_eq!(ping.schema_version, Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn request_validation_and_errors() {
        let mut svc = AppServices::new();
        let e = svc
            .create_project(CreateProjectRequest {
                dir: "  ".into(),
                name: "x".into(),
            })
            .expect_err("empty dir");
        assert_eq!(e.code.as_str(), "PARSE");
        let e2 = svc
            .open_project(OpenProjectRequest {
                dir: "/definitely/not/a/ravel/project".into(),
            })
            .expect_err("missing project");
        assert_eq!(e2.code.as_str(), "NOT_FOUND");
        assert!(!e2.retryable);
    }
}
