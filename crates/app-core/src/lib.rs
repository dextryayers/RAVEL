//! RAVEL `app-core` — use-case orchestration (PLAN §14).
//!
//! Owns configuration and the project lifecycle (create/open/info/audit) on top
//! of `project-store`, publishing domain events on `event-system`. It knows
//! nothing about Tauri, the frontend, Ghidra/Rizin, or LLM vendors — those are
//! adapters over this crate (`app-services`, PHASE-08 MCP, PHASE-09 AI).

use event_system::{DomainEvent, EventBus};
use project_store::{ProjectDbInfo, ProjectStore};
use serde::{Deserialize, Serialize};
use shared_types::{Limits, RavelError};
use std::path::Path;
use telemetry::AuditEvent;

/// Runtime configuration (defaults are the PLAN App. J.2 caps).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// Resource limits enforced across loader/graph/IPC.
    pub limits: Limits,
    /// Scheduler concurrency (analysis passes, decompiles).
    pub max_concurrent_tasks: usize,
    /// Scheduler queue bound beyond concurrency (backpressure).
    pub task_queue_bound: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            max_concurrent_tasks: 4,
            task_queue_bound: 64,
        }
    }
}

impl Config {
    /// Validate limits and scheduler caps (zero is a configuration bug, not a default).
    pub fn validate(&self) -> Result<(), RavelError> {
        self.limits.validate()?;
        if self.max_concurrent_tasks == 0 || self.task_queue_bound == 0 {
            return Err(RavelError::Internal {
                bug: "scheduler caps must be > 0".into(),
            });
        }
        Ok(())
    }
}

/// Application core bound to one open project store + event bus.
pub struct AppCore {
    store: ProjectStore,
    bus: EventBus,
    config: Config,
}

impl AppCore {
    /// Create a new project in `dir`, migrate, and announce `ProjectOpened`.
    pub fn create_project(
        dir: &Path,
        name: &str,
        app_version: &str,
        config: Config,
        bus: EventBus,
    ) -> Result<Self, RavelError> {
        config.validate()?;
        let store = ProjectStore::create_in(dir, name, app_version)?;
        let core = Self {
            store,
            bus,
            config,
        };
        core.announce_opened()?;
        Ok(core)
    }

    /// Open an existing project directory.
    pub fn open_project(dir: &Path, config: Config, bus: EventBus) -> Result<Self, RavelError> {
        config.validate()?;
        let store = ProjectStore::open(dir)?;
        let core = Self {
            store,
            bus,
            config,
        };
        core.announce_opened()?;
        Ok(core)
    }

    /// In-memory core for tests/demos (no project row; `info()` will report
    /// `NotFound` until a project exists — by design, no fake data).
    pub fn open_in_memory(config: Config, bus: EventBus) -> Result<Self, RavelError> {
        config.validate()?;
        Ok(Self {
            store: ProjectStore::open_in_memory()?,
            bus,
            config,
        })
    }

    fn announce_opened(&self) -> Result<(), RavelError> {
        if let Ok(project) = self.store.project() {
            self.bus.publish(DomainEvent::ProjectOpened {
                project_id: project.id,
            });
        }
        Ok(())
    }

    /// Active configuration.
    pub fn config(&self) -> &Config {
        &self.config
    }
    /// Underlying store (repositories).
    pub fn store(&self) -> &ProjectStore {
        &self.store
    }
    /// Event bus handle.
    pub fn bus(&self) -> &EventBus {
        &self.bus
    }
    /// Project info snapshot (name, schema version, integrity).
    pub fn info(&self) -> Result<ProjectDbInfo, RavelError> {
        self.store.info()
    }
    /// Append an audit event to the project log.
    pub fn record_audit(&self, event: &AuditEvent) -> Result<(), RavelError> {
        self.store.append_audit(event)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!("ravel-core-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn config_validation() {
        assert!(Config::default().validate().is_ok());
        let mut bad = Config::default();
        bad.max_concurrent_tasks = 0;
        assert!(bad.validate().is_err());
        let mut bad2 = Config::default();
        bad2.limits.max_symbols = 0;
        assert!(bad2.validate().is_err());
    }

    #[tokio::test]
    async fn create_project_announces_and_persists() {
        let dir = temp_dir("create");
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        let core = AppCore::create_project(&dir, "core-demo", "0.1.0", Config::default(), bus)
            .expect("create");
        assert_eq!(core.info().expect("info").project.name, "core-demo");
        let ev = rx.recv().await.expect("ProjectOpened event");
        assert!(matches!(ev, DomainEvent::ProjectOpened { .. }), "{ev:?}");
        core.record_audit(&AuditEvent::new("analyst", "project.create", "ok"))
            .expect("audit");
        assert_eq!(core.store().list_audit(5).expect("list").len(), 1);
        drop(core);
        let reopened = AppCore::open_project(
            &dir,
            Config::default(),
            EventBus::new(4),
        )
        .expect("reopen");
        assert_eq!(reopened.info().expect("info").project.name, "core-demo");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
