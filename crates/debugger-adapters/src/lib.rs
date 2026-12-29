//! Transport-neutral debugger adapter contracts.
//!
//! The adapter layer deliberately separates protocol framing and command
//! construction from process creation. A desktop host may inject a subprocess
//! transport, a test fixture may inject bytes, and neither path can silently
//! bypass the consent/sandbox layer owned by `debugger-core` and
//! `sandbox-manager`.

use debugger_core::{
    BackendKind, Capability, CapabilityCell, CapabilityMatrix, CapabilityStatus, HostPlatform,
    TargetArch,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Maximum DAP payload accepted by the framing codec.
pub const MAX_DAP_PAYLOAD_BYTES: usize = 8 * 1024 * 1024;
/// Maximum DAP header bytes accepted by the framing codec.
pub const MAX_DAP_HEADER_BYTES: usize = 4096;
/// Maximum command arguments accepted by one adapter specification.
pub const MAX_COMMAND_ARGUMENTS: usize = 128;
/// Maximum DAP events retained by one client while awaiting responses.
pub const MAX_DAP_EVENTS: usize = 10_000;

/// A DAP JSON envelope after framing has been removed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DapEnvelope {
    /// Message type (`request`, `response`, or `event`).
    #[serde(rename = "type")]
    pub message_type: String,
    /// Protocol payload.
    #[serde(flatten)]
    pub body: Value,
}

/// A DAP request constructed without shell interpolation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DapRequest {
    /// Sequence number.
    pub seq: u64,
    /// Always `request`.
    #[serde(rename = "type")]
    pub message_type: String,
    /// Command name.
    pub command: String,
    /// Optional structured arguments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Value>,
}

impl DapRequest {
    /// Create a request with a caller-owned monotonically increasing sequence.
    pub fn new(seq: u64, command: impl Into<String>, arguments: Option<Value>) -> Self {
        Self {
            seq,
            message_type: "request".into(),
            command: command.into(),
            arguments,
        }
    }

    fn validate(&self) -> Result<(), AdapterError> {
        if self.message_type != "request" || self.command.trim().is_empty() {
            return Err(AdapterError::InvalidMessage(
                "DAP request type and command are required".into(),
            ));
        }
        Ok(())
    }

    /// Encode this validated request using DAP framing.
    pub fn encode(&self) -> Result<Vec<u8>, AdapterError> {
        self.validate()?;
        DapCodec::encode(self)
    }
}

/// A DAP response useful for request correlation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DapResponse {
    /// Response sequence.
    pub seq: u64,
    /// Always `response`.
    #[serde(rename = "type")]
    pub message_type: String,
    /// Request sequence.
    #[serde(rename = "request_seq")]
    pub request_seq: u64,
    /// Command being answered.
    pub command: String,
    /// Whether the adapter accepted the request.
    pub success: bool,
    /// Optional error message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Optional result body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

/// A DAP event envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DapEvent {
    /// Event sequence.
    pub seq: u64,
    /// Always `event`.
    #[serde(rename = "type")]
    pub message_type: String,
    /// Event name.
    pub event: String,
    /// Optional event body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
}

/// Transport seam for a DAP subprocess or loopback adapter.
///
/// Implementations own process I/O and lifecycle. They must be created only
/// after the caller has prepared a consented sandbox; this trait intentionally
/// has no constructor that launches an executable.
pub trait DapTransport {
    /// Write one complete framed message.
    fn write(&mut self, bytes: &[u8]) -> Result<(), AdapterError>;
    /// Read the next available transport chunk.
    fn read(&mut self) -> Result<Vec<u8>, AdapterError>;
}

/// Small request/response DAP client with event retention.
pub struct DapClient<T> {
    transport: T,
    codec: DapCodec,
    next_seq: u64,
    events: Vec<DapEvent>,
}

impl<T: DapTransport> DapClient<T> {
    /// Construct a client with sequence numbers starting at one.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            codec: DapCodec::default(),
            next_seq: 1,
            events: Vec::new(),
        }
    }

    /// Send one request and wait for its correlated response.
    pub fn request(
        &mut self,
        command: impl Into<String>,
        arguments: Option<Value>,
    ) -> Result<DapResponse, AdapterError> {
        let request = DapRequest::new(self.next_seq, command, arguments);
        self.next_seq = self
            .next_seq
            .checked_add(1)
            .ok_or_else(|| AdapterError::Limit("DAP sequence overflow".into()))?;
        self.transport.write(&request.encode()?)?;
        for _ in 0..64 {
            let chunk = self.transport.read()?;
            if chunk.is_empty() {
                return Err(AdapterError::InvalidMessage(
                    "DAP transport returned an empty chunk".into(),
                ));
            }
            for value in self.codec.push(&chunk)? {
                let message_type = value
                    .get("type")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AdapterError::InvalidMessage("DAP message type is missing".into()))?;
                match message_type {
                    "event" => {
                        if self.events.len() >= MAX_DAP_EVENTS {
                            return Err(AdapterError::Limit(
                                "DAP retained event cap exceeded".into(),
                            ));
                        }
                        self.events.push(
                            serde_json::from_value(value)
                                .map_err(|error| AdapterError::Json(error.to_string()))?,
                        );
                    }
                    "response" => {
                        let response: DapResponse = serde_json::from_value(value)
                            .map_err(|error| AdapterError::Json(error.to_string()))?;
                        if response.request_seq == request.seq {
                            return Ok(response);
                        }
                        return Err(AdapterError::InvalidMessage(format!(
                            "DAP response request_seq {} does not match outstanding request {}",
                            response.request_seq, request.seq
                        )));
                    }
                    _ => {
                        return Err(AdapterError::InvalidMessage(
                            "DAP message type is unsupported".into(),
                        ));
                    }
                }
            }
        }
        Err(AdapterError::InvalidMessage(
            "DAP response was not received within the frame budget".into(),
        ))
    }

    /// Borrow events received while awaiting responses.
    pub fn events(&self) -> &[DapEvent] {
        &self.events
    }

    /// Recover the injected transport after the session has been stopped.
    pub fn into_transport(self) -> T {
        self.transport
    }
}

/// Incremental DAP `Content-Length` codec.
#[derive(Clone, Debug, Default)]
pub struct DapCodec {
    buffer: Vec<u8>,
}

impl DapCodec {
    /// Encode one JSON message using DAP framing.
    pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, AdapterError> {
        let payload =
            serde_json::to_vec(message).map_err(|error| AdapterError::Json(error.to_string()))?;
        if payload.len() > MAX_DAP_PAYLOAD_BYTES {
            return Err(AdapterError::Limit("DAP payload".into()));
        }
        let mut framed = format!("Content-Length: {}\r\n\r\n", payload.len()).into_bytes();
        framed.extend(payload);
        Ok(framed)
    }

    /// Feed arbitrary transport bytes and return every complete JSON message.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<Value>, AdapterError> {
        if self.buffer.len().saturating_add(bytes.len())
            > MAX_DAP_PAYLOAD_BYTES.saturating_add(MAX_DAP_HEADER_BYTES)
        {
            return Err(AdapterError::Limit("DAP receive buffer".into()));
        }
        self.buffer.extend_from_slice(bytes);
        let mut messages = Vec::new();
        loop {
            let Some(separator) = find_header_end(&self.buffer) else {
                if self.buffer.len() > MAX_DAP_HEADER_BYTES {
                    return Err(AdapterError::InvalidMessage(
                        "DAP header terminator not found within cap".into(),
                    ));
                }
                break;
            };
            if separator > MAX_DAP_HEADER_BYTES {
                return Err(AdapterError::Limit("DAP header".into()));
            }
            let header = std::str::from_utf8(&self.buffer[..separator])
                .map_err(|_| AdapterError::InvalidMessage("DAP header is not UTF-8".into()))?;
            let length = parse_content_length(header)?;
            if length > MAX_DAP_PAYLOAD_BYTES {
                return Err(AdapterError::Limit("DAP payload".into()));
            }
            let payload_start = separator + 4;
            let payload_end = payload_start
                .checked_add(length)
                .ok_or_else(|| AdapterError::Limit("DAP payload length overflow".into()))?;
            if self.buffer.len() < payload_end {
                break;
            }
            let payload = self.buffer[payload_start..payload_end].to_vec();
            self.buffer.drain(..payload_end);
            messages.push(
                serde_json::from_slice(&payload)
                    .map_err(|error| AdapterError::Json(error.to_string()))?,
            );
        }
        Ok(messages)
    }
}

fn find_header_end(buffer: &[u8]) -> Option<usize> {
    buffer.windows(4).position(|window| window == b"\r\n\r\n")
}

fn parse_content_length(header: &str) -> Result<usize, AdapterError> {
    let value = header
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            (name.trim().eq_ignore_ascii_case("content-length")).then_some(value.trim())
        })
        .ok_or_else(|| AdapterError::InvalidMessage("DAP Content-Length is missing".into()))?;
    value
        .parse::<usize>()
        .map_err(|_| AdapterError::InvalidMessage("DAP Content-Length is invalid".into()))
}

/// A backend command specification. Arguments remain an array so callers can
/// use `Command::new` directly; no shell command is ever produced.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSpec {
    /// Backend family.
    pub backend: BackendKind,
    /// Executable name resolved by the host.
    pub executable: String,
    /// Fixed adapter arguments.
    pub fixed_args: Vec<String>,
    /// Whether the backend speaks DAP.
    pub dap: bool,
    /// Human-readable install guidance.
    pub install_hint: String,
}

impl CommandSpec {
    /// Build a safe argv vector for a target. Target and user arguments are
    /// separate values, never concatenated into a shell string.
    pub fn argv(&self, target: &str, target_args: &[String]) -> Result<Vec<String>, AdapterError> {
        if target.trim().is_empty() || target_args.len() > MAX_COMMAND_ARGUMENTS {
            return Err(AdapterError::InvalidCommand(
                "target and argument count are invalid".into(),
            ));
        }
        if self.executable.trim().is_empty() || self.fixed_args.len() > MAX_COMMAND_ARGUMENTS {
            return Err(AdapterError::InvalidCommand(
                "adapter executable or fixed arguments are invalid".into(),
            ));
        }
        let mut argv = self.fixed_args.clone();
        argv.push(target.into());
        argv.extend(target_args.iter().cloned());
        Ok(argv)
    }
}

/// Canonical user-installed backend command specs.
pub fn command_spec(backend: BackendKind) -> CommandSpec {
    match backend {
        BackendKind::Gdb => CommandSpec {
            backend,
            executable: "gdb".into(),
            fixed_args: vec!["-q".into(), "-i".into(), "dap".into()],
            dap: true,
            install_hint: "Install GDB with DAP support and verify the version in Settings.".into(),
        },
        BackendKind::LldbDap => CommandSpec {
            backend,
            executable: "lldb-dap".into(),
            fixed_args: Vec::new(),
            dap: true,
            install_hint: "Install lldb-dap from the platform LLVM package.".into(),
        },
        BackendKind::Frida => CommandSpec {
            backend,
            executable: "frida".into(),
            fixed_args: vec!["--stdio".into()],
            dap: false,
            install_hint: "Install the user-managed Frida tooling; API monitor support is adapter-specific.".into(),
        },
        BackendKind::DapGeneric => CommandSpec {
            backend,
            executable: String::new(),
            fixed_args: Vec::new(),
            dap: true,
            install_hint: "Configure a DAP-speaking server in backend settings.".into(),
        },
        BackendKind::WindowsDap => CommandSpec {
            backend,
            executable: "ravel-windows-dap".into(),
            fixed_args: Vec::new(),
            dap: true,
            install_hint: "Windows backend is an explicit scope decision and is not bundled.".into(),
        },
    }
}

/// Abstract executable probe. Production hosts can use PATH lookup; tests can
/// provide a deterministic fixture without spawning a process.
pub trait ToolProbe {
    /// Probe an executable and return an optional version string.
    fn probe(&self, executable: &str) -> Option<String>;
}

/// One backend probe result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeResult {
    /// Backend family.
    pub backend: BackendKind,
    /// Executable name.
    pub executable: String,
    /// Version when the tool was found.
    pub version: Option<String>,
    /// Published status.
    pub status: CapabilityStatus,
}

/// Probe a backend without claiming protocol support from mere installation.
///
/// A found executable records its version but stays `NotAssessed`: support
/// requires tested protocol evidence for the exact platform/architecture,
/// never mere presence on PATH (PHASE-15 capability honesty gate).
pub fn probe_backend<P: ToolProbe>(backend: BackendKind, probe: &P) -> ProbeResult {
    let spec = command_spec(backend);
    let version = (!spec.executable.is_empty())
        .then(|| probe.probe(&spec.executable))
        .flatten();
    let status = match &version {
        Some(_) => CapabilityStatus::NotAssessed,
        None => CapabilityStatus::Unavailable {
            reason: spec.install_hint,
        },
    };
    ProbeResult {
        backend,
        executable: spec.executable,
        version,
        status,
    }
}

/// Build an explicit capability matrix from probe results. Probe outcome is
/// copied per cell (installed-but-untested stays `NotAssessed`); cells are
/// never promoted to `Supported` without tested protocol evidence.
pub fn capability_matrix(
    platform: HostPlatform,
    arch: TargetArch,
    probes: &[ProbeResult],
) -> CapabilityMatrix {
    let mut matrix = CapabilityMatrix::empty(1);
    for probe in probes {
        let capabilities = match probe.backend {
            BackendKind::Gdb | BackendKind::LldbDap | BackendKind::DapGeneric => [
                Capability::Launch,
                Capability::Attach,
                Capability::Breakpoints,
                Capability::Registers,
                Capability::MemoryRead,
                Capability::Stack,
                Capability::Threads,
                Capability::Modules,
            ]
            .as_slice(),
            BackendKind::Frida => [Capability::Trace, Capability::Modules].as_slice(),
            BackendKind::WindowsDap => [Capability::Launch, Capability::Attach].as_slice(),
        };
        for capability in capabilities {
            let _ = matrix.insert(CapabilityCell {
                backend: probe.backend,
                platform,
                arch,
                capability: *capability,
                status: probe.status.clone(),
            });
        }
    }
    matrix
}

/// Errors at the adapter boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterError {
    /// JSON could not be encoded/decoded.
    Json(String),
    /// Message was malformed.
    InvalidMessage(String),
    /// Command spec was invalid.
    InvalidCommand(String),
    /// A bounded input exceeded its cap.
    Limit(String),
}

impl std::fmt::Display for AdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(message)
            | Self::InvalidMessage(message)
            | Self::InvalidCommand(message)
            | Self::Limit(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for AdapterError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn dap_codec_handles_fragmented_and_multiple_messages() {
        let first = DapRequest::new(1, "initialize", Some(serde_json::json!({})));
        let second = DapRequest::new(2, "threads", None);
        let mut bytes = first.encode().expect("first");
        bytes.extend(second.encode().expect("second"));
        let split = bytes.len() / 3;
        let mut codec = DapCodec::default();
        assert!(codec.push(&bytes[..split]).expect("partial").is_empty());
        let messages = codec.push(&bytes[split..]).expect("complete");
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["command"], "initialize");
        assert_eq!(messages[1]["command"], "threads");
    }

    #[test]
    fn dap_codec_rejects_missing_or_unbounded_headers() {
        let mut codec = DapCodec::default();
        assert!(codec.push(b"Content-Type: application/json\r\n\r\n{}").is_err());
        assert!(codec.push(&vec![b'x'; MAX_DAP_HEADER_BYTES + 1]).is_err());
    }

    #[test]
    fn command_specs_keep_target_as_an_argv_value() {
        let spec = command_spec(BackendKind::Gdb);
        let argv = spec
            .argv("/tmp/sample;touch /tmp/nope", &[])
            .expect("argv");
        assert_eq!(argv.last().expect("target"), "/tmp/sample;touch /tmp/nope");
        assert!(!argv.iter().any(|value| value == "sh" || value == "-c"));
    }

    struct FixtureProbe(BTreeMap<String, String>);

    impl ToolProbe for FixtureProbe {
        fn probe(&self, executable: &str) -> Option<String> {
            self.0.get(executable).cloned()
        }
    }

    #[test]
    fn capability_matrix_does_not_infer_from_unprobed_tools() {
        let probe = FixtureProbe(BTreeMap::from([("gdb".into(), "14.2".into())]));
        let gdb = probe_backend(BackendKind::Gdb, &probe);
        let lldb = probe_backend(BackendKind::LldbDap, &probe);
        let matrix = capability_matrix(
            HostPlatform::Linux,
            TargetArch::X86_64,
            &[gdb.clone(), lldb.clone()],
        );
        assert_eq!(gdb.status, CapabilityStatus::NotAssessed);
        assert_eq!(gdb.version.as_deref(), Some("14.2"));
        assert!(matches!(lldb.status, CapabilityStatus::Unavailable { .. }));
        assert!(matches!(
            matrix.status(
                BackendKind::LldbDap,
                HostPlatform::Linux,
                TargetArch::X86_64,
                Capability::Launch
            ),
            CapabilityStatus::Unavailable { .. }
        ));
        assert_eq!(
            matrix.status(
                BackendKind::Gdb,
                HostPlatform::Linux,
                TargetArch::X86_64,
                Capability::Launch
            ),
            CapabilityStatus::NotAssessed,
            "installed must not be promoted to tested/support"
        );
    }

    #[test]
    fn dap_client_rejects_response_with_unknown_request_seq() {
        let stale = serde_json::json!({
            "seq": 9,
            "type": "response",
            "request_seq": 99,
            "command": "initialize",
            "success": true
        });
        let fixture = FixtureTransport {
            writes: Vec::new(),
            reads: vec![DapCodec::encode(&stale).expect("stale")],
        };
        let mut client = DapClient::new(fixture);
        assert!(client.request("initialize", None).is_err());
    }

    #[test]
    fn dap_client_caps_retained_events() {
        let mut chunk = Vec::new();
        for seq in 0..=MAX_DAP_EVENTS {
            let event = serde_json::json!({
                "seq": seq + 100,
                "type": "event",
                "event": "stopped"
            });
            chunk.extend(DapCodec::encode(&event).expect("event"));
        }
        let fixture = FixtureTransport {
            writes: Vec::new(),
            reads: vec![chunk],
        };
        let mut client = DapClient::new(fixture);
        assert!(
            matches!(client.request("threads", None), Err(AdapterError::Limit(_))),
            "event flood must hit the retention cap"
        );
    }

    struct FixtureTransport {
        writes: Vec<Vec<u8>>,
        reads: Vec<Vec<u8>>,
    }

    impl DapTransport for FixtureTransport {
        fn write(&mut self, bytes: &[u8]) -> Result<(), AdapterError> {
            self.writes.push(bytes.to_vec());
            Ok(())
        }

        fn read(&mut self) -> Result<Vec<u8>, AdapterError> {
            if self.reads.is_empty() {
                return Err(AdapterError::InvalidMessage("fixture exhausted".into()));
            }
            Ok(self.reads.remove(0))
        }
    }

    #[test]
    fn dap_client_correlates_response_and_retains_events() {
        let event = serde_json::json!({
            "seq": 2,
            "type": "event",
            "event": "initialized"
        });
        let response = serde_json::json!({
            "seq": 3,
            "type": "response",
            "request_seq": 1,
            "command": "initialize",
            "success": true
        });
        let fixture = FixtureTransport {
            writes: Vec::new(),
            reads: vec![
                [DapCodec::encode(&event).expect("event"), DapCodec::encode(&response).expect("response")]
                    .concat(),
            ],
        };
        let mut client = DapClient::new(fixture);
        let result = client
            .request("initialize", Some(serde_json::json!({ "adapterID": "gdb" })))
            .expect("response");
        assert!(result.success);
        assert_eq!(client.events().len(), 1);
        let fixture = client.into_transport();
        assert_eq!(fixture.writes.len(), 1);
        let written_bytes = fixture.writes[0]
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|position| &fixture.writes[0][position + 4..])
            .expect("header");
        let written: Value = serde_json::from_slice(written_bytes).expect("request json");
        assert_eq!(written["command"], "initialize");
    }
}
