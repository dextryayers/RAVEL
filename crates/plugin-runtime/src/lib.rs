//! Policy host for RAVEL plugins.
//!
//! This crate owns package admission, capability approval, lifecycle state,
//! resource accounting, and audit events. It intentionally does not embed an
//! executor: Wasmtime and trusted-native launchers implement [`PluginExecutor`]
//! behind an injected boundary.

use plugin_api::{Capabilities, PluginManifest, PluginRuntime};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// Maximum package bytes admitted by the policy host.
pub const MAX_PACKAGE_BYTES: u64 = 256 * 1024 * 1024;

/// Plugin lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginLifecycle {
    /// Manifest was accepted and package was staged.
    Staged,
    /// Waiting for analyst capability approval.
    ApprovalPending,
    /// Approved and eligible for an injected executor.
    Enabled,
    /// Executor is currently running.
    Running,
    /// Explicitly stopped after a run.
    Stopped,
    /// Disabled by the analyst or host policy.
    Disabled,
    /// Terminal failure; re-enable requires a new approval decision.
    Failed,
}

/// Exact analyst approval for a plugin's requested capabilities.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalGrant {
    /// Capabilities approved by the analyst.
    pub capabilities: Capabilities,
    /// Whether native-trusted runtime is explicitly approved.
    pub allow_native: bool,
    /// Analyst identity.
    pub actor: String,
}

impl ApprovalGrant {
    /// Create a least-privilege grant with native execution denied.
    pub fn for_capabilities(actor: impl Into<String>, capabilities: Capabilities) -> Self {
        Self {
            capabilities,
            allow_native: false,
            actor: actor.into(),
        }
    }

    /// Explicitly opt into a native-trusted plugin after a separate review.
    pub fn allow_native(mut self) -> Self {
        self.allow_native = true;
        self
    }
}

/// Outcome returned by an injected executor after the host call returns.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorOutcome {
    /// Fuel consumed by the invocation.
    pub fuel_used: u64,
    /// Peak linear memory in MiB.
    pub memory_mb: u32,
    /// Wall-clock duration measured by the executor host.
    pub elapsed_ms: u64,
    /// Whether the guest returned normally.
    pub completed: bool,
}

/// Executor seam for Wasmtime, native-trusted, and deterministic fixtures.
pub trait PluginExecutor {
    /// Execute a validated plugin with effective capabilities and manifest
    /// limits. The implementation owns actual process/Wasmtime I/O.
    fn run(
        &mut self,
        manifest: &PluginManifest,
        capabilities: Capabilities,
    ) -> Result<ExecutorOutcome, PluginRuntimeError>;
}

/// Audit event emitted for every lifecycle decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginAuditEvent {
    /// Plugin id.
    pub plugin_id: String,
    /// Action name.
    pub action: String,
    /// Decision label.
    pub decision: String,
    /// Actor or host identity.
    pub actor: String,
    /// Bounded detail.
    pub detail: String,
}

/// Staged plugin record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginRecord {
    /// Validated manifest.
    pub manifest: PluginManifest,
    /// Host-managed package root.
    pub package_root: PathBuf,
    /// Current lifecycle state.
    pub state: PluginLifecycle,
    /// Current effective capabilities.
    pub effective_capabilities: Capabilities,
    /// Lifecycle audit.
    pub audit: Vec<PluginAuditEvent>,
}

/// Policy host and plugin registry.
#[derive(Clone, Debug)]
pub struct PluginHost {
    root: PathBuf,
    records: BTreeMap<String, PluginRecord>,
}

impl PluginHost {
    /// Construct a host rooted at a manager-owned plugin directory.
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            records: BTreeMap::new(),
        }
    }

    /// Stage a validated package without executing it.
    pub fn stage(
        &mut self,
        manifest: PluginManifest,
        package_root: PathBuf,
        package_bytes: u64,
    ) -> Result<String, PluginRuntimeError> {
        manifest
            .validate()
            .map_err(|error| PluginRuntimeError::InvalidManifest(error.to_string()))?;
        if package_bytes > MAX_PACKAGE_BYTES {
            return Err(PluginRuntimeError::Limit("package bytes".into()));
        }
        if !package_root.starts_with(&self.root) || package_root == self.root {
            return Err(PluginRuntimeError::PathEscape);
        }
        validate_entry(&manifest.plugin.entry)?;
        let id = manifest.plugin.id.clone();
        if self.records.contains_key(&id) {
            return Err(PluginRuntimeError::Conflict("plugin id already staged".into()));
        }
        let mut record = PluginRecord {
            manifest,
            package_root,
            state: PluginLifecycle::Staged,
            effective_capabilities: Capabilities::default(),
            audit: Vec::new(),
        };
        record.audit.push(audit(&id, "stage", "accepted", "host", "package staged"));
        self.records.insert(id.clone(), record);
        Ok(id)
    }

    /// Apply an exact analyst grant and compute the capability intersection.
    pub fn approve(
        &mut self,
        id: &str,
        grant: ApprovalGrant,
    ) -> Result<Capabilities, PluginRuntimeError> {
        let record = self
            .records
            .get_mut(id)
            .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))?;
        if grant.actor.trim().is_empty() {
            record.audit.push(audit(
                id,
                "approve",
                "denied",
                "unknown",
                "approver identity is required",
            ));
            return Err(PluginRuntimeError::ApprovalRequired(
                "approver identity is required".into(),
            ));
        }
        // Fresh approval is the recovery path out of Disabled, Stopped, and
        // Failed; effective capabilities are recomputed from the new grant.
        if record.state != PluginLifecycle::Staged
            && record.state != PluginLifecycle::ApprovalPending
            && record.state != PluginLifecycle::Disabled
            && record.state != PluginLifecycle::Stopped
            && record.state != PluginLifecycle::Failed
        {
            return Err(PluginRuntimeError::InvalidTransition);
        }
        if record.manifest.plugin.runtime == PluginRuntime::NativeTrusted && !grant.allow_native {
            record.audit.push(audit(
                id,
                "approve",
                "denied",
                &grant.actor,
                "native-trusted runtime requires explicit native approval",
            ));
            return Err(PluginRuntimeError::ApprovalRequired(
                "native-trusted runtime approval is missing".into(),
            ));
        }
        let effective = intersect(record.manifest.capabilities, grant.capabilities);
        record.effective_capabilities = effective;
        record.state = PluginLifecycle::ApprovalPending;
        record.audit.push(audit(
            id,
            "approve",
            "accepted",
            &grant.actor,
            "requested capabilities intersected with analyst grant",
        ));
        Ok(effective)
    }

    /// Enable a plugin only after approval was recorded.
    pub fn enable(&mut self, id: &str) -> Result<(), PluginRuntimeError> {
        let record = self
            .records
            .get_mut(id)
            .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))?;
        if record.state != PluginLifecycle::ApprovalPending {
            return Err(PluginRuntimeError::ApprovalRequired(
                "plugin requires an analyst approval before enable".into(),
            ));
        }
        record.state = PluginLifecycle::Enabled;
        record
            .audit
            .push(audit(id, "enable", "accepted", "host", "plugin enabled"));
        Ok(())
    }

    /// Execute once through the injected executor and enforce manifest limits.
    pub fn start<E: PluginExecutor>(
        &mut self,
        id: &str,
        executor: &mut E,
    ) -> Result<ExecutorOutcome, PluginRuntimeError> {
        let (manifest, capabilities, limits) = {
            let record = self
                .records
                .get(id)
                .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))?;
            if record.state != PluginLifecycle::Enabled {
                return Err(PluginRuntimeError::InvalidTransition);
            }
            (
                record.manifest.clone(),
                record.effective_capabilities,
                record.manifest.limits,
            )
        };
        self.records
            .get_mut(id)
            .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))?
            .state = PluginLifecycle::Running;
        let result = executor.run(&manifest, capabilities);
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(error) => {
                self.fail(id, "executor_error", &error.to_string());
                return Err(error);
            }
        };
        let timeout_ms = u64::from(limits.timeout_s).saturating_mul(1000);
        if outcome.fuel_used > limits.fuel
            || outcome.memory_mb > limits.memory_mb
            || outcome.elapsed_ms > timeout_ms
            || !outcome.completed
        {
            let detail = format!(
                "fuel={}; memory_mb={}; elapsed_ms={}; completed={}",
                outcome.fuel_used, outcome.memory_mb, outcome.elapsed_ms, outcome.completed
            );
            self.fail(id, "resource_exceeded", &detail);
            return Err(PluginRuntimeError::ResourceExceeded(detail));
        }
        let record = self
            .records
            .get_mut(id)
            .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))?;
        record.state = PluginLifecycle::Stopped;
        record
            .audit
            .push(audit(id, "stop", "completed", "host", "plugin invocation completed"));
        Ok(outcome)
    }

    /// Disable a plugin and make future calls require fresh approval.
    pub fn disable(&mut self, id: &str) -> Result<(), PluginRuntimeError> {
        let record = self
            .records
            .get_mut(id)
            .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))?;
        record.state = PluginLifecycle::Disabled;
        record.effective_capabilities = Capabilities::default();
        record
            .audit
            .push(audit(id, "disable", "accepted", "analyst", "plugin disabled"));
        Ok(())
    }

    /// Read a plugin's current state.
    pub fn state(&self, id: &str) -> Option<PluginLifecycle> {
        self.records.get(id).map(|record| record.state)
    }

    /// Read the effective, post-approval capabilities.
    pub fn effective_capabilities(&self, id: &str) -> Result<Capabilities, PluginRuntimeError> {
        self.records
            .get(id)
            .map(|record| record.effective_capabilities)
            .ok_or_else(|| PluginRuntimeError::NotFound(id.into()))
    }

    /// Read lifecycle audit events.
    pub fn audit(&self, id: &str) -> &[PluginAuditEvent] {
        self.records
            .get(id)
            .map(|record| record.audit.as_slice())
            .unwrap_or(&[])
    }

    fn fail(&mut self, id: &str, action: &str, detail: &str) {
        if let Some(record) = self.records.get_mut(id) {
            record.state = PluginLifecycle::Failed;
            record
                .audit
                .push(audit(id, action, "failed", "host", detail));
        }
    }
}

fn intersect(requested: Capabilities, granted: Capabilities) -> Capabilities {
    let filesystem = if granted.filesystem == requested.filesystem {
        granted.filesystem
    } else {
        plugin_api::FsAccess::None
    };
    Capabilities {
        read_graph: requested.read_graph && granted.read_graph,
        write_annotations: requested.write_annotations && granted.write_annotations,
        network: requested.network && granted.network,
        filesystem,
    }
}

fn validate_entry(entry: &str) -> Result<(), PluginRuntimeError> {
    let path = Path::new(entry);
    if entry.trim().is_empty()
        || path.is_absolute()
        || path.components().any(|component| component == Component::ParentDir)
    {
        return Err(PluginRuntimeError::PathEscape);
    }
    Ok(())
}

fn audit(
    plugin_id: &str,
    action: &str,
    decision: &str,
    actor: &str,
    detail: &str,
) -> PluginAuditEvent {
    PluginAuditEvent {
        plugin_id: plugin_id.into(),
        action: action.into(),
        decision: decision.into(),
        actor: actor.into(),
        detail: detail.into(),
    }
}

/// Plugin policy errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginRuntimeError {
    /// Manifest failed plugin-api validation.
    InvalidManifest(String),
    /// Package path is outside the host root.
    PathEscape,
    /// Package or resource cap exceeded.
    Limit(String),
    /// Plugin id was not found.
    NotFound(String),
    /// Approval or approval scope is insufficient.
    ApprovalRequired(String),
    /// Lifecycle transition is invalid.
    InvalidTransition,
    /// Plugin id conflicts with an existing record.
    Conflict(String),
    /// Injected executor failed.
    Executor(String),
    /// Outcome exceeded a declared limit.
    ResourceExceeded(String),
}

impl std::fmt::Display for PluginRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidManifest(message)
            | Self::Limit(message)
            | Self::NotFound(message)
            | Self::ApprovalRequired(message)
            | Self::Conflict(message)
            | Self::Executor(message)
            | Self::ResourceExceeded(message) => f.write_str(message),
            Self::PathEscape => f.write_str("plugin path escapes host root"),
            Self::InvalidTransition => f.write_str("invalid plugin lifecycle transition"),
        }
    }
}

impl std::error::Error for PluginRuntimeError {}

#[cfg(test)]
mod tests {
    use super::*;
    use plugin_api::{Capabilities, PluginManifest};
    use std::path::PathBuf;

    fn manifest_toml(runtime: &str, entry: &str) -> String {
        format!(
            r#"
[plugin]
id = "org.example.fixture"
version = "1.0.0"
kind = "analysis"
runtime = "{runtime}"
entry = "{entry}"
ravel_api = "1.x"
licence = "MIT"
[capabilities]
read_graph = true
write_annotations = true
network = true
filesystem = "project-read"
[limits]
fuel = 100
memory_mb = 8
timeout_s = 2
"#
        )
    }

    fn manifest(runtime: &str, entry: &str) -> PluginManifest {
        PluginManifest::parse_toml_str(&manifest_toml(runtime, entry)).expect("manifest")
    }

    #[test]
    fn plugin_is_not_enabled_before_exact_capability_approval() {
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        let id = host
            .stage(manifest("wasm-component", "plugin.wasm"), PathBuf::from("/var/lib/ravel/plugins/org.example.fixture"), 10)
            .expect("stage");
        assert_eq!(host.state(&id), Some(PluginLifecycle::Staged));
        assert!(host.enable(&id).is_err());
        host.approve(&id, ApprovalGrant::for_capabilities(
            "analyst",
            Capabilities {
                read_graph: true,
                ..Capabilities::default()
            },
        ))
        .expect("approve");
        host.enable(&id).expect("enable");
        assert_eq!(
            host.effective_capabilities(&id).expect("caps"),
            Capabilities {
                read_graph: true,
                ..Capabilities::default()
            }
        );
    }

    #[test]
    fn package_entry_and_root_escape_are_rejected() {
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        // Traversal entries are now rejected at manifest parse time.
        assert!(PluginManifest::parse_toml_str(&manifest_toml("wasm-component", "../escape.wasm")).is_err());
        assert!(host
            .stage(manifest("wasm-component", "plugin.wasm"), PathBuf::from("/tmp/outside"), 10)
            .is_err());
    }

    #[test]
    fn resource_exhaustion_transitions_to_failed_and_is_audited() {
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        let id = host
            .stage(manifest("wasm-component", "plugin.wasm"), PathBuf::from("/var/lib/ravel/plugins/org.example.fixture"), 10)
            .expect("stage");
        host.approve(&id, ApprovalGrant::for_capabilities("analyst", Capabilities::default()))
            .expect("approve");
        host.enable(&id).expect("enable");
        let result = host.start(&id, &mut FixtureExecutor {
            outcome: ExecutorOutcome {
                fuel_used: 101,
                memory_mb: 1,
                elapsed_ms: 1,
                completed: true,
            },
        });
        assert!(matches!(result, Err(PluginRuntimeError::ResourceExceeded(_))));
        assert_eq!(host.state(&id), Some(PluginLifecycle::Failed));
        assert!(host.audit(&id).iter().any(|event| event.action == "resource_exceeded"));
    }

    fn ok_outcome() -> ExecutorOutcome {
        ExecutorOutcome {
            fuel_used: 1,
            memory_mb: 1,
            elapsed_ms: 1,
            completed: true,
        }
    }

    #[test]
    fn plugin_can_be_reapproved_and_rerun_after_completion() {
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        let id = host
            .stage(manifest("wasm-component", "plugin.wasm"), PathBuf::from("/var/lib/ravel/plugins/org.example.fixture"), 10)
            .expect("stage");
        host.approve(&id, ApprovalGrant::for_capabilities("analyst", Capabilities::default()))
            .expect("approve");
        host.enable(&id).expect("enable");
        host.start(&id, &mut FixtureExecutor { outcome: ok_outcome() })
            .expect("first run");
        assert_eq!(host.state(&id), Some(PluginLifecycle::Stopped));
        host.approve(&id, ApprovalGrant::for_capabilities("analyst", Capabilities::default()))
            .expect("fresh approval after stop");
        host.enable(&id).expect("re-enable");
        host.start(&id, &mut FixtureExecutor { outcome: ok_outcome() })
            .expect("second run");
    }

    #[test]
    fn failed_plugin_accepts_fresh_approval() {
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        let id = host
            .stage(manifest("wasm-component", "plugin.wasm"), PathBuf::from("/var/lib/ravel/plugins/org.example.fixture"), 10)
            .expect("stage");
        host.approve(&id, ApprovalGrant::for_capabilities("analyst", Capabilities::default()))
            .expect("approve");
        host.enable(&id).expect("enable");
        let _ = host.start(&id, &mut FixtureExecutor {
            outcome: ExecutorOutcome { fuel_used: 101, memory_mb: 1, elapsed_ms: 1, completed: true },
        });
        assert_eq!(host.state(&id), Some(PluginLifecycle::Failed));
        host.approve(&id, ApprovalGrant::for_capabilities("analyst", Capabilities::default()))
            .expect("fresh approval after failure");
        host.enable(&id).expect("re-enable");
        host.start(&id, &mut FixtureExecutor { outcome: ok_outcome() })
            .expect("run after fresh approval");
    }

    #[test]
    fn approve_rejects_empty_actor_identity() {
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        let id = host
            .stage(manifest("wasm-component", "plugin.wasm"), PathBuf::from("/var/lib/ravel/plugins/org.example.fixture"), 10)
            .expect("stage");
        assert!(host
            .approve(&id, ApprovalGrant::for_capabilities("  ", Capabilities::default()))
            .is_err());
        assert_eq!(host.state(&id), Some(PluginLifecycle::Staged));
    }

    #[test]
    fn example_plugin_manifests_parse_stage_and_intersect() {
        // PHASE-17.03 examples are contract-level until a guest host
        // lands: manifests must validate under the strict plugin-api
        // rules and stage through the policy host, labelled by runtime
        // truth (wasm-component, not yet executed).
        let examples = ["format-demo", "analysis-demo", "ui-panel-demo"];
        let mut host = PluginHost::new(PathBuf::from("/var/lib/ravel/plugins"));
        for example in examples {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/plugins")
                .join(example)
                .join("plugin.toml");
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|_| panic!("example manifest missing: {}", path.display()));
            let manifest = PluginManifest::parse_toml_str(&text)
                .unwrap_or_else(|error| panic!("example {example} must validate: {error}"));
            assert_eq!(
                manifest.plugin.runtime,
                PluginRuntime::WasmComponent,
                "{example} must declare the sandboxed runtime"
            );
            let root = PathBuf::from("/var/lib/ravel/plugins")
                .join(manifest.plugin.id.clone());
            let id = host.stage(manifest, root, 10).expect("stage example");
            assert_eq!(host.state(&id), Some(PluginLifecycle::Staged));
        }
        // Analysis example requests write_annotations; a default grant
        // intersects it away — unapproved capability never effective.
        let id = host
            .approve(
                "org.example.ravel-analysis-demo",
                ApprovalGrant::for_capabilities("analyst", Capabilities::default()),
            )
            .expect("approve analysis example");
        assert!(!id.write_annotations, "ungranted write must intersect to deny");
    }

    struct FixtureExecutor {
        outcome: ExecutorOutcome,
    }

    impl PluginExecutor for FixtureExecutor {
        fn run(
            &mut self,
            _manifest: &PluginManifest,
            _capabilities: Capabilities,
        ) -> Result<ExecutorOutcome, PluginRuntimeError> {
            Ok(self.outcome.clone())
        }
    }
}
