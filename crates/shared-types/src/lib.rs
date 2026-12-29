//! RAVEL `shared-types` — IDs, the canonical address model (PLAN App. B.2),
//! provenance/confidence (App. B.3), the error taxonomy (App. B.4), resource
//! limits (App. J.2), and pagination cursors (App. G.1).
//!
//! Dependency rule: this crate depends on `serde`/`uuid`/`thiserror` only.
//! It must never grow UI, Tauri, vendor-engine, or LLM-provider types.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// Current time as unix milliseconds (audit/DB timestamps).
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Whether `s` is exactly 64 lowercase/uppercase hex chars (a SHA-256 digest).
pub fn is_hex_sha256(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

macro_rules! id_newtype {
    ($name:ident, $doc:expr) => {
        #[doc = $doc]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// Generate a fresh random identifier.
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
            /// Wrap an existing UUID.
            pub fn from_uuid(u: Uuid) -> Self {
                Self(u)
            }
            /// Inner UUID.
            pub fn as_uuid(&self) -> Uuid {
                self.0
            }
            /// Nil identifier (used only as a sentinel in tests/diagnostics).
            pub fn nil() -> Self {
                Self(Uuid::nil())
            }
        }
        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", self.0)
            }
        }
        impl FromStr for $name {
            type Err = RavelError;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Uuid::parse_str(s)
                    .map(Self)
                    .map_err(|e| RavelError::Parse {
                        kind: "invalid id".into(),
                        offset: None,
                        msg: e.to_string(),
                    })
            }
        }
    };
}

id_newtype!(ProjectId, "Project identifier.");
id_newtype!(ImageId, "Binary image identifier (one file hash in a project).");
id_newtype!(
    AddressSpaceId,
    "Address-space identifier (a loaded view of an image)."
);
id_newtype!(FunctionId, "Function identifier (stable across analysis runs).");
id_newtype!(RunId, "Analysis-run identifier.");
id_newtype!(TaskId, "Background-task identifier.");

/// Relative virtual address: offset from an image's preferred base (App. B.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Rva(pub u64);

impl Rva {
    /// Wrap a raw RVA value.
    pub fn new(v: u64) -> Self {
        Self(v)
    }
    /// Raw value.
    pub fn as_u64(self) -> u64 {
        self.0
    }
    /// Convert a VA to RVA under a preferred base; `None` if `va < base`.
    pub fn from_va(va: u64, preferred_base: u64) -> Option<Self> {
        va.checked_sub(preferred_base).map(Self)
    }
    /// Convert back to a display/debug VA.
    pub fn to_va(self, preferred_base: u64) -> Option<u64> {
        preferred_base.checked_add(self.0)
    }
}

/// Canonical address reference — the only address type allowed across seams.
/// A bare `u64` address in a public interface is a review-blocking defect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AddrRef {
    /// Image the address belongs to.
    pub image: ImageId,
    /// Address space within the image.
    pub space: AddressSpaceId,
    /// RVA within the address space.
    pub rva: Rva,
}

impl AddrRef {
    /// Construct from parts.
    pub fn new(image: ImageId, space: AddressSpaceId, rva: Rva) -> Self {
        Self { image, space, rva }
    }
    /// Display VA under a preferred base.
    pub fn va(&self, preferred_base: u64) -> Option<u64> {
        self.rva.to_va(preferred_base)
    }
}

/// Location of bytes inside a source file (raw binaries live outside SQLite).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ByteRef {
    /// Owning image.
    pub image: ImageId,
    /// Byte offset in the source file.
    pub file_offset: u64,
    /// Byte length.
    pub len: u32,
}

/// Qualitative confidence. Percentages are allowed only as corpus metrics (PLAN §37).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Corroborated by symbols/debug info or analyst confirmation.
    Confirmed,
    /// Strong evidence, minor uncertainty.
    High,
    /// Plausible heuristic result.
    Medium,
    /// Weak evidence; shown muted in UI.
    Low,
    /// Unknown (e.g. unresolved indirect branch).
    Unknown,
}

/// Who/what produced a fact (PLAN App. B.3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Provenance {
    /// An analyst edit — shadows every automatic source.
    Analyst {
        /// Analyst display name.
        user: String,
    },
    /// A format parser.
    Parser {
        /// Format name (elf/pe/mach-o/raw…).
        format: String,
        /// Parser crate version.
        version: String,
    },
    /// A RAVEL analysis pass.
    Pass {
        /// Pass name.
        name: String,
        /// Pass version (bump on behaviour change).
        version: u32,
    },
    /// An external backend (Ghidra/Rizin…).
    Backend {
        /// Backend name.
        name: String,
        /// Backend version as installed.
        version: String,
    },
    /// An AI finding (references the finding id).
    Ai {
        /// Finding identifier.
        finding: String,
    },
    /// Runtime evidence from a debug session.
    Runtime {
        /// Debug-session identifier.
        session: String,
    },
    /// Imported from an external source (symbol file, signature DB…).
    Import {
        /// Source description.
        source: String,
    },
}

/// Metadata attached to every derived fact.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactMeta {
    /// Producer of the fact.
    pub provenance: Provenance,
    /// Confidence in the fact.
    pub confidence: Confidence,
    /// Human-readable justification (required unless Confirmed-by-symbol).
    pub rationale: String,
    /// Analysis run that produced it, if any.
    pub run_id: Option<RunId>,
    /// Creation time (unix ms).
    pub created_at_ms: i64,
}

impl FactMeta {
    /// Build metadata stamped "now".
    pub fn new(
        provenance: Provenance,
        confidence: Confidence,
        rationale: impl Into<String>,
    ) -> Self {
        Self {
            provenance,
            confidence,
            rationale: rationale.into(),
            run_id: None,
            created_at_ms: now_ms(),
        }
    }
    /// Attach the producing run id.
    pub fn with_run(mut self, run_id: RunId) -> Self {
        self.run_id = Some(run_id);
        self
    }
}

/// Hard resource limits (PLAN App. J.2). Zero is invalid; exceeding a limit is a
/// typed `Limit` error — never silent truncation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    /// Maximum source file size accepted by the loader (bytes).
    pub max_file_bytes: u64,
    /// Maximum symbols parsed per image.
    pub max_symbols: u64,
    /// Maximum sections per image.
    pub max_sections: u64,
    /// Maximum extracted strings per image.
    pub max_strings: u64,
    /// Maximum graph-query traversal depth.
    pub max_graph_depth: u32,
    /// Maximum nodes materialised per graph query response.
    pub max_graph_nodes: u64,
    /// Maximum bytes per interactive IPC payload.
    pub max_ipc_payload_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_bytes: 4 * 1024 * 1024 * 1024,
            max_symbols: 2_000_000,
            max_sections: 4096,
            max_strings: 2_000_000,
            max_graph_depth: 6,
            max_graph_nodes: 100_000,
            max_ipc_payload_bytes: 1024 * 1024,
        }
    }
}

impl Limits {
    /// Validate all limits are non-zero.
    pub fn validate(&self) -> Result<(), RavelError> {
        let fields: &[(&str, u64)] = &[
            ("max_file_bytes", self.max_file_bytes),
            ("max_symbols", self.max_symbols),
            ("max_sections", self.max_sections),
            ("max_strings", self.max_strings),
            ("max_graph_nodes", self.max_graph_nodes),
            ("max_ipc_payload_bytes", self.max_ipc_payload_bytes),
        ];
        for (name, v) in fields {
            if *v == 0 {
                return Err(RavelError::Internal {
                    bug: format!("limit {name} must be > 0"),
                });
            }
        }
        if self.max_graph_depth == 0 {
            return Err(RavelError::Internal {
                bug: "limit max_graph_depth must be > 0".into(),
            });
        }
        // Ceilings (PHASE-02): an effectively unbounded cap defeats
        // backpressure, so oversized configuration is a bug, not a preference.
        let ceilings: &[(&str, u64, u64)] = &[
            ("max_file_bytes", self.max_file_bytes, 64 * 1024 * 1024 * 1024),
            ("max_symbols", self.max_symbols, 10_000_000),
            ("max_sections", self.max_sections, 65_536),
            ("max_strings", self.max_strings, 10_000_000),
            ("max_graph_nodes", self.max_graph_nodes, 1_000_000),
            (
                "max_ipc_payload_bytes",
                self.max_ipc_payload_bytes,
                64 * 1024 * 1024,
            ),
        ];
        for (name, value, ceiling) in ceilings {
            if *value > *ceiling {
                return Err(RavelError::Internal {
                    bug: format!("limit {name}={value} exceeds ceiling {ceiling}"),
                });
            }
        }
        if self.max_graph_depth > 64 {
            return Err(RavelError::Internal {
                bug: format!(
                    "limit max_graph_depth={} exceeds ceiling 64",
                    self.max_graph_depth
                ),
            });
        }
        Ok(())
    }
}

/// Wire error codes (PLAN App. B.4). Serialised verbatim to IPC/MCP clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WireCode {
    /// Input could not be parsed.
    Parse,
    /// A resource limit was exceeded.
    LimitExceeded,
    /// Referenced entity does not exist.
    NotFound,
    /// Fact conflicts with an existing (usually analyst) fact.
    Conflict,
    /// Feature unsupported in this build/context.
    Unsupported,
    /// Operation was cancelled by the caller.
    Cancelled,
    /// Operation timed out.
    Timeout,
    /// Permission tier denied the action.
    PermissionDenied,
    /// External backend failed.
    BackendError,
    /// Persistence layer failed.
    StoreError,
    /// Unexpected internal failure.
    Internal,
    /// Pagination cursor invalid/foreign.
    BadCursor,
}

impl WireCode {
    /// Stable string form.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "PARSE",
            Self::LimitExceeded => "LIMIT_EXCEEDED",
            Self::NotFound => "NOT_FOUND",
            Self::Conflict => "CONFLICT",
            Self::Unsupported => "UNSUPPORTED",
            Self::Cancelled => "CANCELLED",
            Self::Timeout => "TIMEOUT",
            Self::PermissionDenied => "PERMISSION_DENIED",
            Self::BackendError => "BACKEND_ERROR",
            Self::StoreError => "STORE_ERROR",
            Self::Internal => "INTERNAL",
            Self::BadCursor => "BAD_CURSOR",
        }
    }
}

/// The single domain error type crossing every seam (PLAN App. B.4).
#[derive(Debug, thiserror::Error)]
pub enum RavelError {
    /// Malformed/hostile input.
    #[error("parse error ({kind}) at {offset:?}: {msg}")]
    Parse {
        /// What was being parsed.
        kind: String,
        /// Byte offset, if known.
        offset: Option<u64>,
        /// Detail.
        msg: String,
    },
    /// A hard resource limit was hit.
    #[error("limit exceeded: {resource} (limit {limit}, observed {observed})")]
    Limit {
        /// Resource name.
        resource: &'static str,
        /// Configured limit.
        limit: u64,
        /// Observed value.
        observed: u64,
    },
    /// Referenced entity missing.
    #[error("not found: {what} ({id})")]
    NotFound {
        /// Entity kind.
        what: &'static str,
        /// Entity identifier.
        id: String,
    },
    /// Conflicting facts.
    #[error("conflict on {fact}: existing={existing:?} incoming={incoming:?}")]
    Conflict {
        /// Fact description.
        fact: String,
        /// Existing metadata.
        existing: FactMeta,
        /// Incoming metadata.
        incoming: FactMeta,
    },
    /// Feature not supported here.
    #[error("unsupported: {feature}: {reason}")]
    Unsupported {
        /// Feature name.
        feature: String,
        /// Why.
        reason: String,
    },
    /// Caller cancelled.
    #[error("cancelled")]
    Cancelled,
    /// Deadline exceeded.
    #[error("timeout after {after_ms} ms")]
    Timeout {
        /// Deadline in milliseconds.
        after_ms: u64,
    },
    /// Permission tier denied.
    #[error("permission denied: tool {tool} requires tier {tier}")]
    Permission {
        /// Tool name.
        tool: String,
        /// Required tier.
        tier: u8,
    },
    /// External backend failure.
    #[error("backend {name} failed: {msg}")]
    Backend {
        /// Backend name.
        name: String,
        /// Detail.
        msg: String,
    },
    /// Persistence failure.
    #[error("store error: {0}")]
    Store(String),
    /// I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// Pagination cursor invalid.
    #[error("bad cursor: {0}")]
    BadCursor(String),
    /// Internal bug / invariant violation.
    #[error("internal error: {bug}")]
    Internal {
        /// Bug description.
        bug: String,
    },
}

impl RavelError {
    /// Wire code for clients.
    pub fn wire_code(&self) -> WireCode {
        match self {
            Self::Parse { .. } => WireCode::Parse,
            Self::Limit { .. } => WireCode::LimitExceeded,
            Self::NotFound { .. } => WireCode::NotFound,
            Self::Conflict { .. } => WireCode::Conflict,
            Self::Unsupported { .. } => WireCode::Unsupported,
            Self::Cancelled => WireCode::Cancelled,
            Self::Timeout { .. } => WireCode::Timeout,
            Self::Permission { .. } => WireCode::PermissionDenied,
            Self::Backend { .. } => WireCode::BackendError,
            Self::Store(_) => WireCode::StoreError,
            Self::Io(_) => WireCode::StoreError,
            Self::BadCursor(_) => WireCode::BadCursor,
            Self::Internal { .. } => WireCode::Internal,
        }
    }
    /// Whether retrying the same operation could succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Timeout { .. } | Self::Backend { .. } | Self::Store(_))
    }
    /// Actionable hint for the user (rendered verbatim by frontends).
    pub fn hint(&self) -> Option<&'static str> {
        match self {
            Self::Parse { .. } => Some("The file may be corrupt or not a supported format. Open it anyway to inspect raw bytes and strings."),
            Self::Limit { .. } => Some("Raise the limit in Settings, or open a smaller/split input."),
            Self::NotFound { .. } => Some("Refresh the view — the underlying analysis run may have changed."),
            Self::Conflict { .. } => Some("Your existing value was kept. Review the conflict in the inspector to override it."),
            Self::Unsupported { .. } => Some("Install the required backend or choose a supported format/architecture."),
            Self::Cancelled => None,
            Self::Timeout { .. } => Some("Retry, or narrow the scope (single function instead of whole binary)."),
            Self::Permission { .. } => Some("Approve the action in RAVEL, or grant this client trust in MCP settings."),
            Self::Backend { .. } => Some("Check the backend is installed and try again; cached results remain available."),
            Self::Store(_) | Self::Io(_) => Some("Close other RAVEL windows using this project, then retry."),
            Self::BadCursor(_) => Some("Restart the listing from the first page."),
            Self::Internal { .. } => Some("Export diagnostics from Settings before reporting this bug."),
        }
    }
}

/// Client-facing error DTO (App. B.4 wire form).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiError {
    /// Machine-readable code.
    pub code: WireCode,
    /// Human-readable detail.
    pub message: String,
    /// Whether the same call may be retried.
    pub retryable: bool,
    /// Actionable hint, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl From<&RavelError> for ApiError {
    fn from(e: &RavelError) -> Self {
        Self {
            code: e.wire_code(),
            message: e.to_string(),
            retryable: e.is_retryable(),
            hint: e.hint().map(str::to_owned),
        }
    }
}

impl From<RavelError> for ApiError {
    fn from(e: RavelError) -> Self {
        (&e).into()
    }
}

/// Opaque pagination cursor (App. G.1): `v1.` + hex(JSON). Validated on decode;
/// cursors are bound to a run so a foreign/stale cursor fails loudly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageCursor {
    /// Last sort key values of the previous page.
    pub last_key: Vec<String>,
    /// Run the listing belongs to.
    pub run_id: Option<String>,
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn hex_decode(s: &str) -> Result<Vec<u8>, RavelError> {
    if s.len() % 2 != 0 {
        return Err(RavelError::BadCursor("odd hex length".into()));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16);
        let lo = (bytes[i + 1] as char).to_digit(16);
        match (hi, lo) {
            (Some(h), Some(l)) => out.push((h * 16 + l) as u8),
            _ => return Err(RavelError::BadCursor("non-hex character".into())),
        }
        i += 2;
    }
    Ok(out)
}

impl PageCursor {
    /// Encode for transport.
    pub fn encode(&self) -> Result<String, RavelError> {
        let json = serde_json::to_vec(self).map_err(|e| RavelError::Internal {
            bug: format!("cursor encode failed: {e}"),
        })?;
        Ok(format!("v1.{}", hex_encode(&json)))
    }
    /// Decode and validate a client-supplied cursor.
    pub fn decode(s: &str) -> Result<Self, RavelError> {
        let hex = s
            .strip_prefix("v1.")
            .ok_or_else(|| RavelError::BadCursor("missing v1. prefix".into()))?;
        let bytes = hex_decode(hex)?;
        serde_json::from_slice(&bytes)
            .map_err(|e| RavelError::BadCursor(format!("invalid payload: {e}")))
    }
}

/// A page of results with mandatory honesty flags (App. G.1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    /// Page items.
    pub items: Vec<T>,
    /// Cursor for the next page, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    /// Estimated total items, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_estimate: Option<u64>,
    /// True when the server truncated the result set (cap hit).
    pub truncated: bool,
    /// Run the listing was produced from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_id: Option<RunId>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn id_display_parse_roundtrip() {
        let id = ProjectId::new();
        let s = id.to_string();
        assert_eq!(s.parse::<ProjectId>().expect("parse id").as_uuid(), id.as_uuid());
        assert!(ProjectId::from_str("not-a-uuid").is_err());
    }

    #[test]
    fn rva_va_conversion() {
        assert_eq!(Rva::from_va(0x401000, 0x400000), Some(Rva(0x1000)));
        assert_eq!(Rva::from_va(0x100, 0x400000), None);
        assert_eq!(Rva(0x1000).to_va(0x400000), Some(0x401000));
        assert_eq!(Rva(u64::MAX).to_va(0x400000), None);
    }

    #[test]
    fn provenance_and_confidence_serde() {
        let meta = FactMeta::new(
            Provenance::Backend {
                name: "ghidra".into(),
                version: "12.x".into(),
            },
            Confidence::Medium,
            "jump-table pattern match",
        );
        let j = serde_json::to_string(&meta).expect("serialize");
        assert!(j.contains("\"kind\":\"backend\""), "{j}");
        let back: FactMeta = serde_json::from_str(&j).expect("deserialize");
        assert_eq!(back, meta);
    }

    #[test]
    fn error_wire_mapping() {
        let t = RavelError::Timeout { after_ms: 30_000 };
        assert_eq!(t.wire_code(), WireCode::Timeout);
        assert!(t.is_retryable());
        let p = RavelError::Parse {
            kind: "elf".into(),
            offset: Some(16),
            msg: "bad magic".into(),
        };
        assert_eq!(p.wire_code(), WireCode::Parse);
        assert!(!p.is_retryable());
        assert!(p.hint().is_some());
        let api: ApiError = (&p).into();
        assert_eq!(api.code.as_str(), "PARSE");
        assert!(!api.retryable);
    }

    #[test]
    fn cursor_roundtrip_and_tamper() {
        let c = PageCursor {
            last_key: vec!["fn:0x401000".into()],
            run_id: Some("run-1".into()),
        };
        let enc = c.encode().expect("encode");
        assert_eq!(PageCursor::decode(&enc).expect("decode"), c);
        assert!(matches!(
            PageCursor::decode("garbage"),
            Err(RavelError::BadCursor(_))
        ));
        assert!(PageCursor::decode("v1.zz").is_err());
        assert!(PageCursor::decode(&format!("v1.{}", &enc[3..enc.len() - 2])).is_err());
    }

    #[test]
    fn limits_validate() {
        assert!(Limits::default().validate().is_ok());
        let mut bad = Limits::default();
        bad.max_symbols = 0;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn limits_reject_oversized_values() {
        // PHASE-02 gate: caps that are effectively unbounded defeat
        // backpressure and must be rejected at configuration time.
        for mutate in [
            (|limits: &mut Limits| limits.max_file_bytes = u64::MAX) as fn(&mut Limits),
            (|limits: &mut Limits| limits.max_symbols = 100_000_000),
            (|limits: &mut Limits| limits.max_sections = 1_000_000),
            (|limits: &mut Limits| limits.max_strings = 100_000_000),
            (|limits: &mut Limits| limits.max_graph_depth = 10_000),
            (|limits: &mut Limits| limits.max_graph_nodes = 100_000_000),
            (|limits: &mut Limits| limits.max_ipc_payload_bytes = 1024 * 1024 * 1024),
        ] {
            let mut bad = Limits::default();
            mutate(&mut bad);
            assert!(bad.validate().is_err(), "oversized limits must fail: {bad:?}");
        }
    }

    #[test]
    fn sha256_helper() {
        assert!(is_hex_sha256(&"a".repeat(64)));
        assert!(!is_hex_sha256("xyz"));
        assert!(!is_hex_sha256(&"a".repeat(63)));
    }
}
