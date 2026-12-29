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

/// AI provider kinds behind the provider seam (PLAN §28/App. H.5). The
/// concrete clients land in PHASE-09 (`ai-providers`); PHASE-01 fixes the
/// configuration shape only — no network client exists yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    /// No AI provider configured (local-only analysis; honest default).
    #[default]
    None,
    /// Local Ollama server.
    Ollama,
    /// OpenAI-compatible HTTP endpoint.
    OpenAiCompatible,
}

/// Provider configuration (TOML `[provider]`). `api_key_secret` is the
/// *name* of a secret in the OS-keystore/env seam (`telemetry`), never the
/// key itself — keys must not be written to config files or project DBs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// Provider kind.
    #[serde(default)]
    pub kind: ProviderKind,
    /// Base URL (`http://localhost:11434` for local Ollama, `https://…`
    /// for remote OpenAI-compatible endpoints).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// Default model name, when the provider is probed the UI shows the
    /// probed capabilities verbatim (App. H.5) — this is only a preference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Name of the API-key secret in the secret store (never the key).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_secret: Option<String>,
}

impl ProviderConfig {
    /// Validate URL scheme and secret-name shape.
    pub fn validate(&self) -> Result<(), RavelError> {
        if let Some(url) = &self.base_url {
            let ok = url.starts_with("http://") || url.starts_with("https://");
            if !ok || url.len() <= "https://".len() {
                return Err(RavelError::Parse {
                    kind: "config provider".into(),
                    offset: None,
                    msg: format!("provider base_url must be http(s)://… , got {url:?}"),
                });
            }
        }
        if let Some(secret) = &self.api_key_secret {
            if !telemetry::is_valid_secret_name(secret) {
                return Err(RavelError::Parse {
                    kind: "config provider".into(),
                    offset: None,
                    msg: format!("api_key_secret {secret:?} is not a valid secret name"),
                });
            }
        }
        Ok(())
    }
}

/// Partial `[limits]` table from a config file; omitted fields keep the
/// `Limits::default()` values (PLAN App. J.2 caps).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct LimitsToml {
    /// `[limits] max_file_bytes`.
    pub max_file_bytes: Option<u64>,
    /// `[limits] max_symbols`.
    pub max_symbols: Option<u64>,
    /// `[limits] max_sections`.
    pub max_sections: Option<u64>,
    /// `[limits] max_strings`.
    pub max_strings: Option<u64>,
    /// `[limits] max_graph_depth`.
    pub max_graph_depth: Option<u32>,
    /// `[limits] max_graph_nodes`.
    pub max_graph_nodes: Option<u64>,
    /// `[limits] max_ipc_payload_bytes`.
    pub max_ipc_payload_bytes: Option<u64>,
}

impl LimitsToml {
    fn merged(self) -> Limits {
        let d = Limits::default();
        Limits {
            max_file_bytes: self.max_file_bytes.unwrap_or(d.max_file_bytes),
            max_symbols: self.max_symbols.unwrap_or(d.max_symbols),
            max_sections: self.max_sections.unwrap_or(d.max_sections),
            max_strings: self.max_strings.unwrap_or(d.max_strings),
            max_graph_depth: self.max_graph_depth.unwrap_or(d.max_graph_depth),
            max_graph_nodes: self.max_graph_nodes.unwrap_or(d.max_graph_nodes),
            max_ipc_payload_bytes: self
                .max_ipc_payload_bytes
                .unwrap_or(d.max_ipc_payload_bytes),
        }
    }
}

/// On-disk configuration file (`ravel.toml`): limits, scheduler caps,
/// projects directory, and the AI provider seam. Loaded by the desktop
/// shell (`RAVEL_CONFIG` env or user config dir in PHASE-06) and validated
/// before use — an invalid file is a typed error, never silently ignored
/// by core code (the shell logs and falls back to defaults at startup).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct AppSettings {
    /// Partial limits; omitted fields take `Limits::default()`.
    #[serde(default)]
    pub limits: LimitsToml,
    /// Max concurrent background tasks (default 4).
    #[serde(default)]
    pub max_concurrent_tasks: Option<usize>,
    /// Scheduler queue bound beyond concurrency (default 64).
    #[serde(default)]
    pub task_queue_bound: Option<usize>,
    /// Default directory for the project picker (display default only;
    /// projects always live where the analyst chose).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects_dir: Option<String>,
    /// AI provider seam configuration.
    #[serde(default)]
    pub provider: ProviderConfig,
}

impl AppSettings {
    /// Parse settings from TOML text (partial files allowed).
    pub fn from_toml_str(text: &str) -> Result<Self, RavelError> {
        let settings: Self = toml::from_str(text).map_err(|e| RavelError::Parse {
            kind: "config".into(),
            offset: None,
            msg: e.to_string(),
        })?;
        settings.validate()?;
        Ok(settings)
    }

    /// Load settings from a TOML file. A missing file is an `Io` error so
    /// callers can distinguish "not configured" from "configured badly".
    pub fn load_from_toml_file(path: &Path) -> Result<Self, RavelError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_toml_str(&text)
    }

    /// Effective runtime `Config` (merged limits + scheduler caps).
    pub fn to_config(&self) -> Config {
        let d = Config::default();
        Config {
            limits: self.limits.merged(),
            max_concurrent_tasks: self.max_concurrent_tasks.unwrap_or(d.max_concurrent_tasks),
            task_queue_bound: self.task_queue_bound.unwrap_or(d.task_queue_bound),
        }
    }

    /// Validate merged limits, scheduler caps, and provider seam.
    pub fn validate(&self) -> Result<(), RavelError> {
        self.to_config().validate()?;
        self.provider.validate()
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

    #[test]
    fn settings_partial_toml_merges_with_defaults() {
        let s = AppSettings::from_toml_str(
            r#"
            max_concurrent_tasks = 2
            [limits]
            max_symbols = 12345
            [provider]
            kind = "ollama"
            base_url = "http://localhost:11434"
            model = "qwen3"
            "#,
        )
        .expect("settings");
        let cfg = s.to_config();
        assert_eq!(cfg.max_concurrent_tasks, 2);
        assert_eq!(cfg.task_queue_bound, Config::default().task_queue_bound);
        assert_eq!(cfg.limits.max_symbols, 12345);
        assert_eq!(
            cfg.limits.max_file_bytes,
            Config::default().limits.max_file_bytes
        );
        assert_eq!(s.provider.kind, ProviderKind::Ollama);
        assert_eq!(s.provider.model.as_deref(), Some("qwen3"));
    }

    #[test]
    fn settings_empty_is_defaults_and_bad_values_rejected() {
        let s = AppSettings::from_toml_str("").expect("empty");
        assert_eq!(s.to_config(), Config::default());

        // Zero scheduler cap is a config bug, rejected at load.
        assert!(AppSettings::from_toml_str("max_concurrent_tasks = 0").is_err());
        // Zero limit rejected.
        assert!(AppSettings::from_toml_str("[limits]\nmax_symbols = 0\n").is_err());
        // Non-http(s) provider URL rejected.
        assert!(AppSettings::from_toml_str(
            "[provider]\nkind = \"ollama\"\nbase_url = \"ftp://x\"\n"
        )
        .is_err());
        // Secret *values* cannot be smuggled as names with spaces/dots.
        assert!(AppSettings::from_toml_str(
            "[provider]\nkind = \"open-ai-compatible\"\napi_key_secret = \"openai-key\"\n"
        )
        .is_ok()); // name-shaped: stored as reference only, value lives in keystore
        assert!(AppSettings::from_toml_str(
            "[provider]\napi_key_secret = \"has space\"\n"
        )
        .is_err());
    }

    #[test]
    fn settings_load_from_missing_file_is_io_error() {
        let p = std::path::Path::new("/definitely/not/here-ravel.toml");
        let e = AppSettings::load_from_toml_file(p).expect_err("missing file");
        assert!(matches!(e, RavelError::Io(_)), "{e:?}");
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
