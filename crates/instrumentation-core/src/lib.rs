//! Bounded instrumentation contracts for Frida/API-monitor style adapters.
//!
//! This crate stores only normalized events. It does not execute scripts or
//! attach to processes; an adapter must provide those capabilities after the
//! debugger consent/sandbox gates have passed.

use debugger_core::{
    runtime_event_to_evidence, DebuggerError, RuntimeEvent, RuntimeEventKind, RuntimeEvidence,
    MAX_TRACE_EVENTS,
};
use serde::{Deserialize, Serialize};
use shared_types::AddrRef;

/// Maximum bytes retained in one instrumentation detail field.
pub const MAX_EVENT_DETAIL_BYTES: usize = 16 * 1024;

/// Instrumentation event normalized from a backend.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InstrumentationEvent {
    /// API call observed.
    ApiCall {
        /// API/module label.
        api: String,
        /// Optional call address.
        address: Option<AddrRef>,
        /// Bounded argument summary, never raw secrets.
        arguments: String,
        /// Bounded return summary.
        result: Option<String>,
    },
    /// String read observed.
    StringRead {
        /// Address of the read.
        address: Option<AddrRef>,
        /// String value, bounded and redacted by adapter.
        value: String,
    },
    /// Module load observed.
    ModuleLoad {
        /// Module name.
        module: String,
        /// Base address when known.
        address: Option<AddrRef>,
    },
    /// Syscall/OS event observed.
    SystemEvent {
        /// Event label.
        label: String,
        /// Bounded detail.
        detail: String,
    },
}

impl InstrumentationEvent {
    /// Validate detail bounds and required labels.
    pub fn validate(&self) -> Result<(), InstrumentationError> {
        let (label, details): (&str, &[&str]) = match self {
            Self::ApiCall {
                api,
                arguments,
                result,
                ..
            } => (
                api,
                &[
                    arguments.as_str(),
                    result.as_deref().unwrap_or_default(),
                ],
            ),
            Self::StringRead { value, .. } => ("string.read", &[value.as_str()]),
            Self::ModuleLoad { module, .. } => (module, &[]),
            Self::SystemEvent { label, detail } => (label, &[detail.as_str()]),
        };
        if label.trim().is_empty() {
            return Err(InstrumentationError::Invalid("event label is empty".into()));
        }
        if details
            .iter()
            .any(|detail| detail.len() > MAX_EVENT_DETAIL_BYTES)
        {
            return Err(InstrumentationError::Limit);
        }
        Ok(())
    }

    /// Convert to the shared runtime event model.
    pub fn into_runtime_event(
        self,
        session_id: impl Into<String>,
        at_ms: i64,
    ) -> Result<RuntimeEvent, InstrumentationError> {
        self.validate()?;
        let session_id = session_id.into();
        let kind = match self {
            Self::ApiCall {
                api,
                address,
                arguments,
                result,
            } => RuntimeEventKind::Trace {
                label: format!("api:{api}"),
                address,
                detail: format!(
                    "arguments={arguments}; result={}",
                    result.unwrap_or_else(|| "<unavailable>".into())
                ),
            },
            Self::StringRead { address, value } => RuntimeEventKind::Trace {
                label: "string.read".into(),
                address,
                detail: value,
            },
            Self::ModuleLoad { module, address } => RuntimeEventKind::Trace {
                label: "module.load".into(),
                address,
                detail: module,
            },
            Self::SystemEvent { label, detail } => RuntimeEventKind::Trace {
                label,
                address: None,
                detail,
            },
        };
        Ok(RuntimeEvent {
            session_id,
            at_ms,
            kind,
        })
    }
}

/// Bounded trace buffer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TraceBuffer {
    /// Events in arrival order.
    pub events: Vec<RuntimeEvent>,
    /// True if events were dropped after the cap.
    pub truncated: bool,
}

impl TraceBuffer {
    /// Push one validated event without exceeding the global cap.
    pub fn push(&mut self, event: RuntimeEvent) -> Result<(), InstrumentationError> {
        event
            .validate()
            .map_err(InstrumentationError::Debugger)?;
        if self.events.len() >= MAX_TRACE_EVENTS {
            self.truncated = true;
            return Ok(());
        }
        self.events.push(event);
        Ok(())
    }

    /// Convert all retained events to runtime evidence.
    pub fn evidence(&self) -> Result<Vec<RuntimeEvidence>, InstrumentationError> {
        self.events
            .iter()
            .map(|event| runtime_event_to_evidence(event).map_err(InstrumentationError::Debugger))
            .collect()
    }
}

/// Instrumentation session with a trace buffer and disclosure metadata.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct InstrumentationSession {
    /// Session id.
    pub session_id: String,
    /// Trace buffer.
    pub trace: TraceBuffer,
    /// Whether the underlying adapter is attached.
    pub attached: bool,
}

impl InstrumentationSession {
    /// Create a detached session.
    pub fn new(session_id: impl Into<String>) -> Result<Self, InstrumentationError> {
        let session_id = session_id.into();
        if session_id.trim().is_empty() {
            return Err(InstrumentationError::Invalid(
                "instrumentation session id is empty".into(),
            ));
        }
        Ok(Self {
            session_id,
            trace: TraceBuffer::default(),
            attached: false,
        })
    }

    /// Attach only after the host has performed consent/backend checks.
    pub fn mark_attached(&mut self) {
        self.attached = true;
    }

    /// Record one event. Detached sessions reject events to prevent fake
    /// runtime evidence.
    pub fn record(
        &mut self,
        event: InstrumentationEvent,
        at_ms: i64,
    ) -> Result<(), InstrumentationError> {
        if !self.attached {
            return Err(InstrumentationError::NotAttached);
        }
        self.trace.push(event.into_runtime_event(&self.session_id, at_ms)?)
    }
}

/// Instrumentation errors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstrumentationError {
    /// Invalid event/session field.
    Invalid(String),
    /// Detail/event cap exceeded.
    Limit,
    /// Backend event failed debugger validation.
    Debugger(DebuggerError),
    /// Runtime event received before attach.
    NotAttached,
}

impl std::fmt::Display for InstrumentationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) => f.write_str(message),
            Self::Limit => f.write_str("instrumentation event limit exceeded"),
            Self::Debugger(error) => error.fmt(f),
            Self::NotAttached => f.write_str("instrumentation session is not attached"),
        }
    }
}

impl std::error::Error for InstrumentationError {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn detached_session_cannot_fabricate_runtime_events() {
        let mut session = InstrumentationSession::new("session-1").expect("session");
        assert!(matches!(
            session.record(
                InstrumentationEvent::SystemEvent {
                    label: "test".into(),
                    detail: "observed".into(),
                },
                1,
            ),
            Err(InstrumentationError::NotAttached)
        ));
    }

    #[test]
    fn attached_events_become_runtime_evidence() {
        let mut session = InstrumentationSession::new("session-2").expect("session");
        session.mark_attached();
        session
            .record(
                InstrumentationEvent::ApiCall {
                    api: "read".into(),
                    address: None,
                    arguments: "fd=3".into(),
                    result: Some("ok".into()),
                },
                2,
            )
            .expect("record");
        let evidence = session.trace.evidence().expect("evidence");
        assert_eq!(evidence.len(), 1);
        assert!(evidence[0].observation.contains("api:read"));
    }

    #[test]
    fn oversized_trace_detail_is_rejected() {
        let mut session = InstrumentationSession::new("session-3").expect("session");
        session.mark_attached();
        let result = session.record(
            InstrumentationEvent::SystemEvent {
                label: "oversized".into(),
                detail: "x".repeat(MAX_EVENT_DETAIL_BYTES + 1),
            },
            3,
        );
        assert!(matches!(result, Err(InstrumentationError::Limit)));
    }
}
