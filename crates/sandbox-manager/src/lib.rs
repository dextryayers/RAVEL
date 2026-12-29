//! Explicit sandbox policy for dynamic-analysis sessions.
//!
//! This crate does not launch arbitrary processes. It prepares and validates
//! the per-session filesystem/network/resource posture that a backend adapter
//! must consume, and refuses requests that escape the manager's root.

use debugger_core::{
    BackendKind, ConsentDecision, ConsentRecord, ConsentRequest, DebuggerError, HostPlatform,
    NetworkPosture, RequestedPrivilege, TargetArch,
};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

/// Hard upper bound for one session's output budget.
pub const MAX_OUTPUT_BYTES: u64 = 256 * 1024 * 1024;
/// Hard upper bound for one session's memory budget.
pub const MAX_MEMORY_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Hard upper bound for one session's CPU budget.
pub const MAX_CPU_TIME_MS: u64 = 60 * 60 * 1000;

/// Resource posture passed to a backend launcher.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxLimits {
    /// CPU time budget in milliseconds.
    pub cpu_time_ms: u64,
    /// Memory budget in bytes.
    pub memory_bytes: u64,
    /// Combined stdout/stderr/trace output budget.
    pub output_bytes: u64,
}

impl SandboxLimits {
    /// Validate against host-independent hard ceilings.
    pub fn validate(&self) -> Result<(), SandboxError> {
        if self.cpu_time_ms == 0 || self.cpu_time_ms > MAX_CPU_TIME_MS {
            return Err(SandboxError::Limit("cpu_time_ms".into()));
        }
        if self.memory_bytes == 0 || self.memory_bytes > MAX_MEMORY_BYTES {
            return Err(SandboxError::Limit("memory_bytes".into()));
        }
        if self.output_bytes == 0 || self.output_bytes > MAX_OUTPUT_BYTES {
            return Err(SandboxError::Limit("output_bytes".into()));
        }
        Ok(())
    }
}

/// Prepared per-session sandbox handle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxHandle {
    /// Session id.
    pub session_id: String,
    /// Dedicated writable directory.
    pub session_dir: PathBuf,
    /// Read-only target paths.
    pub read_only_paths: Vec<PathBuf>,
    /// Network posture.
    pub network: NetworkPosture,
    /// Resource limits.
    pub limits: SandboxLimits,
}

impl SandboxHandle {
    /// Whether a path is one of the explicitly approved read-only paths.
    pub fn is_approved_read_path(&self, path: &Path) -> bool {
        self.read_only_paths.iter().any(|approved| path == approved)
    }
}

/// Manager for dedicated session directories and policy checks.
#[derive(Clone, Debug)]
pub struct SandboxManager {
    root: PathBuf,
}

impl SandboxManager {
    /// Construct a manager rooted at a dedicated directory.
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, SandboxError> {
        let root = root.into();
        if root.as_os_str().is_empty() {
            return Err(SandboxError::InvalidRoot);
        }
        std::fs::create_dir_all(&root).map_err(|error| SandboxError::Io(error.to_string()))?;
        Ok(Self { root })
    }

    /// Root used for all writable session directories.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Deterministically derive a safe session path from an id.
    pub fn session_dir(&self, session_id: &str) -> Result<PathBuf, SandboxError> {
        if session_id.is_empty()
            || session_id.len() > 96
            || !session_id
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
        {
            return Err(SandboxError::InvalidSessionId);
        }
        Ok(self.root.join(session_id))
    }

    /// Prepare a sandbox only for an approved exact consent record.
    pub fn prepare(&self, consent: &ConsentRecord) -> Result<SandboxHandle, SandboxError> {
        consent
            .request
            .validate()
            .map_err(SandboxError::Debugger)?;
        if consent.decision != ConsentDecision::Approved {
            return Err(SandboxError::ConsentDenied);
        }
        if consent.request.privilege != RequestedPrivilege::User {
            return Err(SandboxError::Debugger(DebuggerError::ConsentRequired(
                "sandbox refuses elevated privilege".into(),
            )));
        }
        let expected = self.session_dir(&consent.request.request_id)?;
        let supplied = Path::new(&consent.request.session_dir);
        if !same_path(supplied, &expected) {
            return Err(SandboxError::PathEscape);
        }
        let limits = SandboxLimits {
            cpu_time_ms: consent.request.cpu_time_ms,
            memory_bytes: consent.request.memory_bytes,
            output_bytes: consent.request.output_bytes,
        };
        limits.validate()?;
        for path in &consent.request.read_only_paths {
            validate_read_only_path(Path::new(path))?;
        }
        std::fs::create_dir_all(&expected)
            .map_err(|error| SandboxError::Io(error.to_string()))?;
        Ok(SandboxHandle {
            session_id: consent.request.request_id.clone(),
            session_dir: expected,
            read_only_paths: consent
                .request
                .read_only_paths
                .iter()
                .map(PathBuf::from)
                .collect(),
            network: consent.request.network.clone(),
            limits,
        })
    }

    /// Explicitly remove one prepared session directory.
    pub fn close(&self, handle: &SandboxHandle) -> Result<(), SandboxError> {
        if !same_path(&handle.session_dir, &self.root.join(&handle.session_id)) {
            return Err(SandboxError::PathEscape);
        }
        if handle.session_dir.exists() {
            std::fs::remove_dir_all(&handle.session_dir)
                .map_err(|error| SandboxError::Io(error.to_string()))?;
        }
        Ok(())
    }

    /// Build a consent request with a manager-owned session directory.
    pub fn request(
        &self,
        request_id: impl Into<String>,
        target: impl Into<String>,
        backend: BackendKind,
        platform: HostPlatform,
        arch: TargetArch,
    ) -> Result<ConsentRequest, SandboxError> {
        let request_id = request_id.into();
        let session_dir = self.session_dir(&request_id)?;
        Ok(ConsentRequest {
            request_id,
            target: target.into(),
            backend,
            platform,
            arch,
            privilege: RequestedPrivilege::User,
            network: NetworkPosture::Disabled,
            read_only_paths: Vec::new(),
            session_dir: session_dir.to_string_lossy().into_owned(),
            cpu_time_ms: 30_000,
            memory_bytes: 512 * 1024 * 1024,
            output_bytes: 16 * 1024 * 1024,
            reason: "dynamic analysis session".into(),
        })
    }
}

fn validate_read_only_path(path: &Path) -> Result<(), SandboxError> {
    if path.as_os_str().is_empty() || path.components().any(|component| component == Component::ParentDir) {
        return Err(SandboxError::PathEscape);
    }
    Ok(())
}

fn same_path(left: &Path, right: &Path) -> bool {
    left.components().eq(right.components())
}

/// Sandbox policy errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SandboxError {
    /// Root path was empty.
    InvalidRoot,
    /// Session id could escape or is malformed.
    InvalidSessionId,
    /// Consent was not approved.
    ConsentDenied,
    /// A supplied path is outside policy.
    PathEscape,
    /// Resource cap invalid.
    Limit(String),
    /// Debugger-core validation failed.
    Debugger(DebuggerError),
    /// Filesystem operation failed.
    Io(String),
}

impl std::fmt::Display for SandboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRoot => f.write_str("sandbox root is empty"),
            Self::InvalidSessionId => f.write_str("invalid sandbox session id"),
            Self::ConsentDenied => f.write_str("sandbox requires approved consent"),
            Self::PathEscape => f.write_str("path escapes sandbox policy"),
            Self::Limit(name) => write!(f, "sandbox limit is invalid: {name}"),
            Self::Debugger(error) => error.fmt(f),
            Self::Io(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for SandboxError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn manager() -> SandboxManager {
        let root = std::env::temp_dir().join(format!("ravel-sandbox-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        SandboxManager::new(root).expect("manager")
    }

    #[test]
    fn manager_owns_session_directory_and_requires_approval() {
        let manager = manager();
        let request = manager
            .request(
                "session-1",
                "/samples/fixture",
                BackendKind::Gdb,
                HostPlatform::Linux,
                TargetArch::X86_64,
            )
            .expect("request");
        let rejected = ConsentRecord {
            request: request.clone(),
            decision: ConsentDecision::Rejected,
            decided_at_ms: 1,
            actor: "analyst".into(),
        };
        assert!(matches!(
            manager.prepare(&rejected),
            Err(SandboxError::ConsentDenied)
        ));
        let approved = ConsentRecord {
            request,
            decision: ConsentDecision::Approved,
            decided_at_ms: 1,
            actor: "analyst".into(),
        };
        let handle = manager.prepare(&approved).expect("prepare");
        assert!(handle.session_dir.starts_with(manager.root()));
        manager.close(&handle).expect("close");
    }

    #[test]
    fn traversal_and_unbounded_limits_are_rejected() {
        let manager = manager();
        assert!(manager.session_dir("../escape").is_err());
        assert!(SandboxLimits {
            cpu_time_ms: 1,
            memory_bytes: MAX_MEMORY_BYTES + 1,
            output_bytes: 1,
        }
        .validate()
        .is_err());
    }

    #[test]
    fn supplied_session_path_must_match_manager_path() {
        let manager = manager();
        let mut request = manager
            .request(
                "session-2",
                "/samples/fixture",
                BackendKind::Gdb,
                HostPlatform::Linux,
                TargetArch::X86_64,
            )
            .expect("request");
        request.session_dir = "/tmp/not-managed".into();
        let consent = ConsentRecord {
            request,
            decision: ConsentDecision::Approved,
            decided_at_ms: 1,
            actor: "analyst".into(),
        };
        assert!(matches!(
            manager.prepare(&consent),
            Err(SandboxError::PathEscape)
        ));
    }
}
