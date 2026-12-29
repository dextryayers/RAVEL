//! Provider-neutral dynamic-analysis contracts.
//!
//! `debugger-core` owns session lifecycle, consent, capability honesty, and
//! bounded event types. Backend crates may control a process only through the
//! [`DebuggerBackend`] seam after a validated [`ConsentRecord`] exists.

use serde::{Deserialize, Serialize};
use shared_types::{AddrRef, Confidence, FactMeta};
use std::collections::BTreeMap;

/// Maximum memory bytes returned by one interactive read.
pub const MAX_MEMORY_READ_BYTES: u32 = 1024 * 1024;
/// Maximum trace events retained by a session buffer.
pub const MAX_TRACE_EVENTS: usize = 100_000;
/// Maximum UTF-8 bytes retained in one backend diagnostic.
pub const MAX_DIAGNOSTIC_BYTES: usize = 16 * 1024;
/// Consent ceilings, aligned with `sandbox-manager` session budgets so a
/// consent record cannot approve limits the sandbox would reject anyway.
pub const MAX_CONSENT_CPU_TIME_MS: u64 = 60 * 60 * 1000;
/// Maximum session memory budget approvable by consent.
pub const MAX_CONSENT_MEMORY_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// Maximum session output/trace budget approvable by consent.
pub const MAX_CONSENT_OUTPUT_BYTES: u64 = 256 * 1024 * 1024;
/// Maximum read-only paths in one consent request.
pub const MAX_CONSENT_READ_ONLY_PATHS: usize = 32;
/// Maximum network allowlist entries in one consent request.
pub const MAX_CONSENT_NETWORK_ENTRIES: usize = 32;
/// Maximum bytes in one path or allowlist entry string.
pub const MAX_CONSENT_PATH_BYTES: usize = 4096;
/// Maximum stack frames returned by one controller read.
pub const MAX_STACK_FRAMES: u32 = 1024;
/// Maximum registers in one controller snapshot.
pub const MAX_REGISTERS: usize = 256;

/// Backend family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    /// GNU debugger through MI/DAP.
    Gdb,
    /// LLDB DAP server.
    LldbDap,
    /// Frida instrumentation runtime.
    Frida,
    /// Generic DAP-speaking server.
    DapGeneric,
    /// Windows debugging adapter under assessment.
    WindowsDap,
}

/// Host platform used by capability negotiation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostPlatform {
    /// Linux host.
    Linux,
    /// macOS host.
    Macos,
    /// Windows host.
    Windows,
    /// Android host.
    Android,
    /// Unknown or unsupported host.
    Unknown,
}

/// Target architecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetArch {
    /// 32-bit x86.
    X86,
    /// 64-bit x86.
    X86_64,
    /// 32-bit ARM.
    Arm,
    /// 64-bit ARM.
    Aarch64,
    /// 32-bit RISC-V.
    Riscv32,
    /// 64-bit RISC-V.
    Riscv64,
    /// Unknown target.
    Unknown,
}

/// Debugger capability.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Start a target under the backend.
    Launch,
    /// Attach to an existing process.
    Attach,
    /// Set software breakpoints.
    Breakpoints,
    /// Set conditional breakpoints.
    ConditionalBreakpoints,
    /// Set watchpoints.
    Watchpoints,
    /// Read registers.
    Registers,
    /// Read target memory.
    MemoryRead,
    /// Read stack frames.
    Stack,
    /// Enumerate threads.
    Threads,
    /// Enumerate loaded modules.
    Modules,
    /// Start/stop tracing.
    Trace,
}

/// One capability matrix cell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityCell {
    /// Backend family.
    pub backend: BackendKind,
    /// Host platform.
    pub platform: HostPlatform,
    /// Target architecture.
    pub arch: TargetArch,
    /// Capability.
    pub capability: Capability,
    /// Availability status.
    pub status: CapabilityStatus,
}

/// Honest capability status shown in UI and APIs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CapabilityStatus {
    /// Tested and available.
    Supported {
        /// Backend version or test provenance.
        tested_with: String,
    },
    /// Not available in this build/environment.
    Unavailable {
        /// Actionable reason.
        reason: String,
    },
    /// Not yet validated for this matrix cell.
    NotAssessed,
}

/// Published capability matrix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityMatrix {
    /// Matrix revision.
    pub revision: u32,
    /// Capability cells.
    pub cells: Vec<CapabilityCell>,
}

impl CapabilityMatrix {
    /// Create a matrix with no capabilities falsely assumed.
    pub fn empty(revision: u32) -> Self {
        Self {
            revision,
            cells: Vec::new(),
        }
    }

    /// Add one explicit capability cell, rejecting duplicates.
    pub fn insert(&mut self, cell: CapabilityCell) -> Result<(), DebuggerError> {
        if self.cells.iter().any(|existing| {
            existing.backend == cell.backend
                && existing.platform == cell.platform
                && existing.arch == cell.arch
                && existing.capability == cell.capability
        }) {
            return Err(DebuggerError::Conflict("duplicate capability cell".into()));
        }
        self.cells.push(cell);
        Ok(())
    }

    /// Query a cell. Unknown is not silently promoted to supported.
    pub fn status(
        &self,
        backend: BackendKind,
        platform: HostPlatform,
        arch: TargetArch,
        capability: Capability,
    ) -> CapabilityStatus {
        self.cells
            .iter()
            .find(|cell| {
                cell.backend == backend
                    && cell.platform == platform
                    && cell.arch == arch
                    && cell.capability == capability
            })
            .map(|cell| cell.status.clone())
            .unwrap_or(CapabilityStatus::NotAssessed)
    }
}

/// Network posture requested for a dynamic session.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum NetworkPosture {
    /// No network access.
    Disabled,
    /// Only explicitly listed destinations.
    Allowlist {
        /// Host/port or CIDR entries reviewed by the analyst.
        entries: Vec<String>,
    },
}

/// Privilege level requested by a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestedPrivilege {
    /// Run as the current unprivileged user.
    User,
    /// Request elevated privileges; normally refused by policy.
    Elevated,
}

/// Analyst consent request shown before launch/attach.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsentRequest {
    /// Stable request id.
    pub request_id: String,
    /// Display target path or process identity.
    pub target: String,
    /// Backend selected for the session.
    pub backend: BackendKind,
    /// Host platform.
    pub platform: HostPlatform,
    /// Target architecture.
    pub arch: TargetArch,
    /// Requested privileges.
    pub privilege: RequestedPrivilege,
    /// Network posture.
    pub network: NetworkPosture,
    /// Read-only target paths available to the session.
    pub read_only_paths: Vec<String>,
    /// Dedicated session directory.
    pub session_dir: String,
    /// CPU time budget in milliseconds.
    pub cpu_time_ms: u64,
    /// Memory budget in bytes.
    pub memory_bytes: u64,
    /// Combined output/trace budget in bytes.
    pub output_bytes: u64,
    /// Human-readable reason.
    pub reason: String,
}

impl ConsentRequest {
    /// Validate that a request is bounded and cannot accidentally become an
    /// unrestricted execution path.
    pub fn validate(&self) -> Result<(), DebuggerError> {
        if self.request_id.trim().is_empty()
            || self.target.trim().is_empty()
            || self.session_dir.trim().is_empty()
        {
            return Err(DebuggerError::InvalidConsent(
                "request_id, target, and session_dir are required".into(),
            ));
        }
        if self.privilege == RequestedPrivilege::Elevated {
            return Err(DebuggerError::ConsentRequired(
                "elevated privilege requires a separately reviewed host policy".into(),
            ));
        }
        if self.cpu_time_ms == 0 || self.memory_bytes == 0 || self.output_bytes == 0 {
            return Err(DebuggerError::InvalidConsent(
                "resource budgets must be greater than zero".into(),
            ));
        }
        if self.cpu_time_ms > MAX_CONSENT_CPU_TIME_MS
            || self.memory_bytes > MAX_CONSENT_MEMORY_BYTES
            || self.output_bytes > MAX_CONSENT_OUTPUT_BYTES
        {
            return Err(DebuggerError::InvalidConsent(
                "resource budgets exceed consent ceilings".into(),
            ));
        }
        if self.read_only_paths.len() > MAX_CONSENT_READ_ONLY_PATHS {
            return Err(DebuggerError::InvalidConsent(
                "too many read-only paths in consent request".into(),
            ));
        }
        for path in std::iter::once(&self.target)
            .chain(std::iter::once(&self.session_dir))
            .chain(self.read_only_paths.iter())
        {
            if path.trim().is_empty() || path.len() > MAX_CONSENT_PATH_BYTES {
                return Err(DebuggerError::InvalidConsent(
                    "consent path is empty or exceeds the length cap".into(),
                ));
            }
            if path.split(['/', '\\']).any(|component| component == "..") {
                return Err(DebuggerError::InvalidConsent(
                    "consent path contains a parent-directory component".into(),
                ));
            }
        }
        if let NetworkPosture::Allowlist { entries } = &self.network {
            if entries.is_empty() || entries.len() > MAX_CONSENT_NETWORK_ENTRIES {
                return Err(DebuggerError::InvalidConsent(
                    "network allowlist must contain 1..=32 entries".into(),
                ));
            }
            if entries.iter().any(|entry| {
                entry.trim().is_empty()
                    || entry.len() > MAX_CONSENT_PATH_BYTES
                    || entry.chars().any(char::is_whitespace)
            }) {
                return Err(DebuggerError::InvalidConsent(
                    "network allowlist entries must be non-empty tokens".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Analyst decision for one exact consent request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsentRecord {
    /// Original request.
    pub request: ConsentRequest,
    /// Decision.
    pub decision: ConsentDecision,
    /// Unix timestamp.
    pub decided_at_ms: i64,
    /// Analyst identity.
    pub actor: String,
}

/// Consent decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsentDecision {
    /// The exact request may start.
    Approved,
    /// The request must not start.
    Rejected,
}

/// Session lifecycle state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// Session object exists but is not consented.
    Created,
    /// Waiting for analyst decision.
    ConsentPending,
    /// Backend process is being started.
    Starting,
    /// Backend controls a running session.
    Running,
    /// Session stopped cleanly.
    Stopped,
    /// Session failed and cannot be resumed.
    Failed,
}

impl SessionState {
    /// Validate a lifecycle transition.
    pub fn can_transition(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Created, Self::ConsentPending)
                | (Self::ConsentPending, Self::Starting)
                | (Self::ConsentPending, Self::Stopped)
                | (Self::Starting, Self::Running)
                | (Self::Starting, Self::Failed)
                | (Self::Running, Self::Stopped)
                | (Self::Running, Self::Failed)
        )
    }
}

/// Debugger session metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugSession {
    /// Session id.
    pub session_id: String,
    /// Lifecycle state.
    pub state: SessionState,
    /// Backend.
    pub backend: BackendKind,
    /// Target architecture.
    pub arch: TargetArch,
    /// Consent record, once decided.
    pub consent: Option<ConsentRecord>,
    /// Session event count.
    pub event_count: usize,
}

impl DebugSession {
    /// New session starts in a non-running state.
    pub fn new(
        session_id: impl Into<String>,
        backend: BackendKind,
        arch: TargetArch,
    ) -> Result<Self, DebuggerError> {
        let session_id = session_id.into();
        if session_id.trim().is_empty() {
            return Err(DebuggerError::InvalidSession("session id is empty".into()));
        }
        Ok(Self {
            session_id,
            state: SessionState::Created,
            backend,
            arch,
            consent: None,
            event_count: 0,
        })
    }

    /// Attach a consent decision and advance to the correct state.
    pub fn apply_consent(&mut self, record: ConsentRecord) -> Result<(), DebuggerError> {
        record.request.validate()?;
        if record.request.request_id != self.session_id {
            return Err(DebuggerError::InvalidConsent(
                "consent request does not match session id".into(),
            ));
        }
        if self.state != SessionState::ConsentPending {
            return Err(DebuggerError::InvalidTransition {
                from: self.state,
                to: SessionState::Starting,
            });
        }
        self.consent = Some(record.clone());
        let next = match record.decision {
            ConsentDecision::Approved => SessionState::Starting,
            ConsentDecision::Rejected => SessionState::Stopped,
        };
        self.state = next;
        Ok(())
    }

    /// Move the session through a validated lifecycle transition.
    pub fn transition(&mut self, next: SessionState) -> Result<(), DebuggerError> {
        if !self.state.can_transition(next) {
            return Err(DebuggerError::InvalidTransition {
                from: self.state,
                to: next,
            });
        }
        self.state = next;
        Ok(())
    }
}

/// Register value snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterSnapshot {
    /// Register name to canonical display value.
    pub registers: BTreeMap<String, String>,
}

/// Stack frame snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackFrame {
    /// Frame index.
    pub index: u32,
    /// Instruction address when known.
    pub address: Option<AddrRef>,
    /// Symbol/function label when known.
    pub function: Option<String>,
    /// Module label when known.
    pub module: Option<String>,
}

/// Bounded memory snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySnapshot {
    /// Start address.
    pub address: AddrRef,
    /// Bytes encoded as lowercase hex.
    pub bytes_hex: String,
    /// Whether the backend returned fewer bytes than requested.
    pub partial: bool,
}

impl MemorySnapshot {
    /// Validate that the snapshot is bounded and byte-aligned.
    pub fn validate(&self) -> Result<(), DebuggerError> {
        if self.bytes_hex.len() % 2 != 0
            || !self.bytes_hex.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err(DebuggerError::InvalidMemory(
                "memory bytes must be an even-length hexadecimal string".into(),
            ));
        }
        if self.bytes_hex.len() / 2 > MAX_MEMORY_READ_BYTES as usize {
            return Err(DebuggerError::LimitExceeded("memory snapshot cap".into()));
        }
        Ok(())
    }
}

/// Runtime event emitted by a backend/session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuntimeEvent {
    /// Session id.
    pub session_id: String,
    /// Unix timestamp.
    pub at_ms: i64,
    /// Event payload.
    pub kind: RuntimeEventKind,
}

/// Runtime event kinds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RuntimeEventKind {
    /// Process stopped at an address.
    Stopped {
        /// Stop reason.
        reason: String,
        /// Address when known.
        address: Option<AddrRef>,
    },
    /// Process exited.
    Exited {
        /// Exit code when known.
        code: Option<i32>,
    },
    /// Breakpoint hit.
    BreakpointHit {
        /// Breakpoint id.
        breakpoint_id: String,
        /// Address.
        address: AddrRef,
    },
    /// Trace call or API event.
    Trace {
        /// Event label.
        label: String,
        /// Address when known.
        address: Option<AddrRef>,
        /// Bounded detail.
        detail: String,
    },
    /// Backend diagnostic.
    Diagnostic {
        /// Safe diagnostic text.
        message: String,
    },
}

impl RuntimeEvent {
    /// Validate event payload size and identity.
    pub fn validate(&self) -> Result<(), DebuggerError> {
        if self.session_id.trim().is_empty() {
            return Err(DebuggerError::InvalidSession("event session id is empty".into()));
        }
        if let RuntimeEventKind::Diagnostic { message }
        | RuntimeEventKind::Trace { detail: message, .. } = &self.kind
        {
            if message.len() > MAX_DIAGNOSTIC_BYTES {
                return Err(DebuggerError::LimitExceeded("diagnostic detail cap".into()));
            }
        }
        Ok(())
    }
}

/// Runtime evidence written back to the graph/AI context.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuntimeEvidence {
    /// Evidence id.
    pub id: String,
    /// Source session.
    pub session_id: String,
    /// Address, when event is address-aware.
    pub address: Option<AddrRef>,
    /// Human-readable observation.
    pub observation: String,
    /// Provenance metadata.
    pub meta: FactMeta,
}

/// Backend seam. Concrete GDB/LLDB/Frida adapters must enforce the supplied
/// consent before calling any method that controls a target.
pub trait DebuggerBackend: Send {
    /// Launch under a previously approved session.
    fn launch(&mut self, session: &DebugSession) -> Result<(), DebuggerError>;
    /// Attach under a previously approved session.
    fn attach(&mut self, session: &DebugSession, process_id: u32) -> Result<(), DebuggerError>;
    /// Detach and release backend resources.
    fn detach(&mut self) -> Result<(), DebuggerError>;
    /// Read registers.
    fn registers(&mut self) -> Result<RegisterSnapshot, DebuggerError>;
    /// Read bounded memory.
    fn read_memory(
        &mut self,
        address: AddrRef,
        length: u32,
    ) -> Result<MemorySnapshot, DebuggerError>;
    /// Read stack frames.
    fn stack(&mut self, limit: u32) -> Result<Vec<StackFrame>, DebuggerError>;
    /// Continue execution.
    fn continue_execution(&mut self) -> Result<(), DebuggerError>;
    /// Step one instruction/source unit.
    fn step(&mut self) -> Result<(), DebuggerError>;
}

/// One consent-bound backend session.
///
/// The controller is the only supported call path from a host to a backend:
/// `launch` and `attach` reject every state except the exact approved
/// `Starting` state, while `stop` always attempts backend cleanup before
/// returning.
pub struct SessionController<B> {
    /// Session metadata and consent.
    pub session: DebugSession,
    /// Injected backend implementation.
    backend: B,
    /// Bounded runtime events retained for evidence export.
    events: Vec<RuntimeEvent>,
    /// True once a backend launch/attach attempt has begun, including
    /// partial starts that reported failure: `stop` must still detach.
    backend_started: bool,
}

impl<B: DebuggerBackend> SessionController<B> {
    /// Create a controller around a non-running session and backend.
    pub fn new(session: DebugSession, backend: B) -> Self {
        Self {
            session,
            backend,
            events: Vec::new(),
            backend_started: false,
        }
    }

    /// Approve or reject the exact pending request.
    pub fn apply_consent(&mut self, record: ConsentRecord) -> Result<(), DebuggerError> {
        self.session.apply_consent(record)
    }

    /// Launch only after exact approved consent moved the session to Starting.
    pub fn launch(&mut self) -> Result<(), DebuggerError> {
        self.ensure_startable()?;
        self.backend_started = true;
        if let Err(error) = self.backend.launch(&self.session) {
            self.session.state = SessionState::Failed;
            return Err(error);
        }
        self.session.transition(SessionState::Running)
    }

    /// Attach only after exact approved consent moved the session to Starting.
    pub fn attach(&mut self, process_id: u32) -> Result<(), DebuggerError> {
        self.ensure_startable()?;
        if process_id == 0 {
            return Err(DebuggerError::Backend("process id must be non-zero".into()));
        }
        self.backend_started = true;
        if let Err(error) = self.backend.attach(&self.session, process_id) {
            self.session.state = SessionState::Failed;
            return Err(error);
        }
        self.session.transition(SessionState::Running)
    }

    /// Record a validated event from the attached backend.
    pub fn record_event(&mut self, event: RuntimeEvent) -> Result<(), DebuggerError> {
        if self.session.state != SessionState::Running {
            return Err(DebuggerError::Backend(
                "runtime event received while session is not running".into(),
            ));
        }
        event.validate()?;
        if event.session_id != self.session.session_id {
            return Err(DebuggerError::InvalidSession(
                "runtime event session does not match controller".into(),
            ));
        }
        if self.events.len() >= MAX_TRACE_EVENTS {
            return Err(DebuggerError::LimitExceeded("runtime event cap".into()));
        }
        self.events.push(event);
        self.session.event_count = self.events.len();
        Ok(())
    }

    /// Borrow retained events for evidence export.
    pub fn events(&self) -> &[RuntimeEvent] {
        &self.events
    }

    /// Convert retained events into graph/AI evidence.
    pub fn evidence(&self) -> Result<Vec<RuntimeEvidence>, DebuggerError> {
        self.events.iter().map(runtime_event_to_evidence).collect()
    }

    /// Detach and close the session. Backend cleanup is attempted before the
    /// state is marked stopped; a cleanup failure is surfaced and marks the
    /// session failed rather than being swallowed.
    pub fn stop(&mut self) -> Result<(), DebuggerError> {
        if self.backend_started {
            // Cleanup runs even when launch/attach reported failure after a
            // partial start; the session is only Stopped once detach succeeds.
            if let Err(error) = self.backend.detach() {
                self.session.state = SessionState::Failed;
                return Err(error);
            }
            self.backend_started = false;
            self.session.state = SessionState::Stopped;
            return Ok(());
        }
        if self.session.state == SessionState::Running {
            self.session.transition(SessionState::Stopped)?;
        }
        Ok(())
    }

    /// Bounded register snapshot from a running session.
    pub fn registers(&mut self) -> Result<RegisterSnapshot, DebuggerError> {
        let snapshot = self.backend_mut()?.registers()?;
        if snapshot.registers.len() > MAX_REGISTERS
            || snapshot.registers.iter().any(|(name, value)| {
                name.trim().is_empty() || name.len() > 128 || value.len() > 256
            })
        {
            return Err(DebuggerError::LimitExceeded("register snapshot cap".into()));
        }
        Ok(snapshot)
    }

    /// Bounded memory read; oversized requests are rejected before the
    /// backend is called, and the returned address must match the request.
    pub fn read_memory(
        &mut self,
        address: AddrRef,
        length: u32,
    ) -> Result<MemorySnapshot, DebuggerError> {
        if length == 0 || length > MAX_MEMORY_READ_BYTES {
            return Err(DebuggerError::LimitExceeded(
                "memory read length outside 1..=cap".into(),
            ));
        }
        let snapshot = self.backend_mut()?.read_memory(address, length)?;
        snapshot.validate()?;
        if snapshot.address != address {
            return Err(DebuggerError::Backend(
                "backend returned memory for a different address".into(),
            ));
        }
        Ok(snapshot)
    }

    /// Bounded stack walk; returned frame counts must respect the limit.
    pub fn stack(&mut self, limit: u32) -> Result<Vec<StackFrame>, DebuggerError> {
        if limit == 0 || limit > MAX_STACK_FRAMES {
            return Err(DebuggerError::LimitExceeded(
                "stack limit outside 1..=cap".into(),
            ));
        }
        let frames = self.backend_mut()?.stack(limit)?;
        if frames.len() > limit as usize {
            return Err(DebuggerError::LimitExceeded("backend exceeded stack limit".into()));
        }
        Ok(frames)
    }

    /// Mutable backend access for adapter-specific protocol operations after
    /// the controller has reached Running.
    pub fn backend_mut(&mut self) -> Result<&mut B, DebuggerError> {
        if self.session.state != SessionState::Running {
            return Err(DebuggerError::Backend(
                "backend operation requires a running session".into(),
            ));
        }
        Ok(&mut self.backend)
    }

    fn ensure_startable(&self) -> Result<(), DebuggerError> {
        if self.session.state != SessionState::Starting {
            return Err(DebuggerError::ConsentRequired(
                "backend launch/attach requires exact approved consent".into(),
            ));
        }
        if !matches!(
            self.session.consent.as_ref().map(|record| record.decision),
            Some(ConsentDecision::Approved)
        ) {
            return Err(DebuggerError::ConsentRequired(
                "backend launch/attach requires approved consent".into(),
            ));
        }
        Ok(())
    }
}

/// Dynamic-analysis errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebuggerError {
    /// Consent payload invalid.
    InvalidConsent(String),
    /// Session payload invalid.
    InvalidSession(String),
    /// Session transition invalid.
    InvalidTransition {
        /// Current state.
        from: SessionState,
        /// Requested next state.
        to: SessionState,
    },
    /// Consent is required.
    ConsentRequired(String),
    /// Memory payload invalid.
    InvalidMemory(String),
    /// Resource cap exceeded.
    LimitExceeded(String),
    /// Backend unavailable.
    BackendUnavailable(String),
    /// Backend protocol failure.
    Backend(String),
    /// Duplicate state.
    Conflict(String),
}

impl std::fmt::Display for DebuggerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConsent(message)
            | Self::InvalidSession(message)
            | Self::ConsentRequired(message)
            | Self::InvalidMemory(message)
            | Self::LimitExceeded(message)
            | Self::BackendUnavailable(message)
            | Self::Backend(message)
            | Self::Conflict(message) => f.write_str(message),
            Self::InvalidTransition { from, to } => {
                write!(f, "invalid session transition from {from:?} to {to:?}")
            }
        }
    }
}

impl std::error::Error for DebuggerError {}

/// Convert a validated runtime event into evidence with runtime provenance.
pub fn runtime_event_to_evidence(event: &RuntimeEvent) -> Result<RuntimeEvidence, DebuggerError> {
    event.validate()?;
    let (address, observation) = match &event.kind {
        RuntimeEventKind::Stopped { reason, address } => {
            (*address, format!("runtime stopped: {reason}"))
        }
        RuntimeEventKind::Exited { code } => (None, format!("runtime exited with code {code:?}")),
        RuntimeEventKind::BreakpointHit {
            breakpoint_id,
            address,
        } => (Some(*address), format!("breakpoint {breakpoint_id} hit")),
        RuntimeEventKind::Trace {
            label,
            address,
            detail,
        } => (*address, format!("trace {label}: {detail}")),
        RuntimeEventKind::Diagnostic { message } => (None, format!("backend diagnostic: {message}")),
    };
    Ok(RuntimeEvidence {
        id: format!("runtime:{}:{}", event.session_id, event.at_ms),
        session_id: event.session_id.clone(),
        address,
        observation,
        meta: FactMeta::new(
            shared_types::Provenance::Runtime {
                session: event.session_id.clone(),
            },
            Confidence::Confirmed,
            "observed during a consented runtime session",
        ),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use shared_types::Rva;

    #[derive(Default)]
    struct FakeBackend {
        launched: bool,
        detached: bool,
        launch_fails: bool,
        memory_reads: u32,
    }

    impl DebuggerBackend for FakeBackend {
        fn launch(&mut self, _session: &DebugSession) -> Result<(), DebuggerError> {
            self.launched = true;
            if self.launch_fails {
                return Err(DebuggerError::Backend("fixture partial start".into()));
            }
            Ok(())
        }
        fn attach(&mut self, _session: &DebugSession, _process_id: u32) -> Result<(), DebuggerError> {
            self.launched = true;
            Ok(())
        }
        fn detach(&mut self) -> Result<(), DebuggerError> {
            self.detached = true;
            Ok(())
        }
        fn registers(&mut self) -> Result<RegisterSnapshot, DebuggerError> {
            Ok(RegisterSnapshot { registers: BTreeMap::new() })
        }
        fn read_memory(
            &mut self,
            address: AddrRef,
            _length: u32,
        ) -> Result<MemorySnapshot, DebuggerError> {
            self.memory_reads += 1;
            Ok(MemorySnapshot { address, bytes_hex: String::new(), partial: false })
        }
        fn stack(&mut self, _limit: u32) -> Result<Vec<StackFrame>, DebuggerError> {
            Ok(Vec::new())
        }
        fn continue_execution(&mut self) -> Result<(), DebuggerError> {
            Ok(())
        }
        fn step(&mut self) -> Result<(), DebuggerError> {
            Ok(())
        }
    }

    fn consent(session: &str, decision: ConsentDecision) -> ConsentRecord {
        ConsentRecord {
            request: ConsentRequest {
                request_id: session.into(),
                target: "/samples/fixture".into(),
                backend: BackendKind::Gdb,
                platform: HostPlatform::Linux,
                arch: TargetArch::X86_64,
                privilege: RequestedPrivilege::User,
                network: NetworkPosture::Disabled,
                read_only_paths: vec!["/samples/fixture".into()],
                session_dir: "/tmp/ravel-session".into(),
                cpu_time_ms: 10_000,
                memory_bytes: 64 * 1024 * 1024,
                output_bytes: 1024 * 1024,
                reason: "fixture inspection".into(),
            },
            decision,
            decided_at_ms: 1,
            actor: "analyst".into(),
        }
    }

    #[test]
    fn consent_rejects_oversized_budgets_and_traversal_paths() {
        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.cpu_time_ms = MAX_CONSENT_CPU_TIME_MS + 1;
        assert!(record.request.validate().is_err(), "CPU budget above ceiling");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.memory_bytes = MAX_CONSENT_MEMORY_BYTES + 1;
        assert!(record.request.validate().is_err(), "memory budget above ceiling");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.output_bytes = MAX_CONSENT_OUTPUT_BYTES + 1;
        assert!(record.request.validate().is_err(), "output budget above ceiling");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.session_dir = "/tmp/ravel/../escape".into();
        assert!(record.request.validate().is_err(), "session_dir traversal");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.read_only_paths = vec!["/samples/../etc".into()];
        assert!(record.request.validate().is_err(), "read-only path traversal");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.network = NetworkPosture::Allowlist {
            entries: vec!["".into()],
        };
        assert!(record.request.validate().is_err(), "empty allowlist entry");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.network = NetworkPosture::Allowlist {
            entries: vec!["host name".into()],
        };
        assert!(record.request.validate().is_err(), "whitespace allowlist entry");

        let mut record = consent("session-bounds", ConsentDecision::Approved);
        record.request.read_only_paths = vec!["/samples".into(); MAX_CONSENT_READ_ONLY_PATHS + 1];
        assert!(record.request.validate().is_err(), "too many read-only paths");
    }

    #[test]
    fn session_cannot_run_without_exact_approved_consent() {
        let mut session = DebugSession::new("session-1", BackendKind::Gdb, TargetArch::X86_64)
            .expect("session");
        assert!(session.transition(SessionState::Running).is_err());
        session.transition(SessionState::ConsentPending).expect("pending");
        session.apply_consent(consent("session-1", ConsentDecision::Rejected))
            .expect("reject");
        assert_eq!(session.state, SessionState::Stopped);
        assert!(session.transition(SessionState::Starting).is_err());
    }

    #[test]
    fn approved_consent_has_bounded_lifecycle() {
        let mut session = DebugSession::new("session-2", BackendKind::Gdb, TargetArch::X86_64)
            .expect("session");
        session.transition(SessionState::ConsentPending).expect("pending");
        session.apply_consent(consent("session-2", ConsentDecision::Approved))
            .expect("approve");
        assert_eq!(session.state, SessionState::Starting);
        session.transition(SessionState::Running).expect("running");
        session.transition(SessionState::Stopped).expect("stopped");
    }

    #[test]
    fn capability_matrix_never_promotes_unknown_cells() {
        let matrix = CapabilityMatrix::empty(1);
        assert_eq!(
            matrix.status(
                BackendKind::Gdb,
                HostPlatform::Linux,
                TargetArch::X86_64,
                Capability::Launch
            ),
            CapabilityStatus::NotAssessed
        );
    }

    #[test]
    fn runtime_evidence_is_address_aware_and_validated() {
        let event = RuntimeEvent {
            session_id: "session-1".into(),
            at_ms: 42,
            kind: RuntimeEventKind::Trace {
                label: "call".into(),
                address: None,
                detail: "observed".into(),
            },
        };
        let evidence = runtime_event_to_evidence(&event).expect("evidence");
        assert_eq!(evidence.meta.provenance, shared_types::Provenance::Runtime {
            session: "session-1".into()
        });
    }

    #[test]
    fn memory_snapshot_rejects_unbounded_or_malformed_bytes() {
        let address = AddrRef {
            image: shared_types::ImageId::new(),
            space: shared_types::AddressSpaceId::new(),
            rva: Rva::new(0x1000),
        };
        assert!(MemorySnapshot {
            address,
            bytes_hex: "abc".into(),
            partial: false,
        }
        .validate()
        .is_err());
        assert!(MemorySnapshot {
            address,
            bytes_hex: "00".repeat(MAX_MEMORY_READ_BYTES as usize + 1),
            partial: false,
        }
        .validate()
        .is_err());
    }

    #[test]
    fn controller_never_calls_backend_before_approval() {
        let session =
            DebugSession::new("controller-1", BackendKind::Gdb, TargetArch::X86_64).expect("session");
        let mut controller = SessionController::new(session, FakeBackend::default());
        assert!(matches!(
            controller.launch(),
            Err(DebuggerError::ConsentRequired(_))
        ));
        controller
            .session
            .transition(SessionState::ConsentPending)
            .expect("pending");
        controller
            .apply_consent(consent("controller-1", ConsentDecision::Approved))
            .expect("consent");
        controller.launch().expect("launch");
        assert_eq!(controller.session.state, SessionState::Running);
    }

    fn running_controller(backend: FakeBackend) -> SessionController<FakeBackend> {
        let session =
            DebugSession::new("controller-running", BackendKind::Gdb, TargetArch::X86_64)
                .expect("session");
        let mut controller = SessionController::new(session, backend);
        controller
            .session
            .transition(SessionState::ConsentPending)
            .expect("pending");
        controller
            .apply_consent(consent("controller-running", ConsentDecision::Approved))
            .expect("consent");
        controller.launch().expect("launch");
        controller
    }

    #[test]
    fn stop_cleans_backend_even_after_failed_launch() {
        let session =
            DebugSession::new("controller-failed", BackendKind::Gdb, TargetArch::X86_64)
                .expect("session");
        let mut controller =
            SessionController::new(session, FakeBackend { launch_fails: true, ..Default::default() });
        controller
            .session
            .transition(SessionState::ConsentPending)
            .expect("pending");
        controller
            .apply_consent(consent("controller-failed", ConsentDecision::Approved))
            .expect("consent");
        assert!(controller.launch().is_err());
        assert_eq!(controller.session.state, SessionState::Failed);
        controller.stop().expect("stop must still clean up a partially started backend");
        assert!(controller.backend.detached, "detach must run after partial launch");
        assert_eq!(controller.session.state, SessionState::Stopped);
    }

    #[test]
    fn bounded_reads_reject_oversized_requests_before_backend() {
        let mut controller = running_controller(FakeBackend::default());
        let address = AddrRef {
            image: shared_types::ImageId::new(),
            space: shared_types::AddressSpaceId::new(),
            rva: Rva::new(0x1000),
        };
        assert!(controller.read_memory(address, 0).is_err());
        assert!(controller.read_memory(address, MAX_MEMORY_READ_BYTES + 1).is_err());
        assert_eq!(controller.backend.memory_reads, 0, "backend must not be called");
        assert!(controller.stack(0).is_err());
        assert!(controller.stack(MAX_STACK_FRAMES + 1).is_err());
        assert!(controller.read_memory(address, 16).is_ok());
        assert_eq!(controller.backend.memory_reads, 1);
    }

    #[test]
    fn bounded_reads_require_a_running_session() {
        let session =
            DebugSession::new("controller-idle", BackendKind::Gdb, TargetArch::X86_64)
                .expect("session");
        let mut controller = SessionController::new(session, FakeBackend::default());
        assert!(controller.registers().is_err());
        assert!(controller.stack(1).is_err());
    }

    #[test]
    fn controller_stops_with_backend_cleanup_and_exports_events() {
        let session =
            DebugSession::new("controller-2", BackendKind::Gdb, TargetArch::X86_64).expect("session");
        let mut controller = SessionController::new(session, FakeBackend::default());
        controller
            .session
            .transition(SessionState::ConsentPending)
            .expect("pending");
        controller
            .apply_consent(consent("controller-2", ConsentDecision::Approved))
            .expect("consent");
        controller.launch().expect("launch");
        controller
            .record_event(RuntimeEvent {
                session_id: "controller-2".into(),
                at_ms: 10,
                kind: RuntimeEventKind::Stopped {
                    reason: "breakpoint".into(),
                    address: None,
                },
            })
            .expect("event");
        assert_eq!(controller.evidence().expect("evidence").len(), 1);
        controller.stop().expect("stop");
        assert_eq!(controller.session.state, SessionState::Stopped);
        assert!(controller.backend_mut().is_err());
    }
}
