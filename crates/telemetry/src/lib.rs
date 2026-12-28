//! RAVEL `telemetry` — tracing initialisation, secret/path redaction for logs,
//! and the audit-event seam (PLAN §35/App. J.5).
//!
//! Rules: logs never contain binary contents, API keys, or full home paths.
//! Telemetry is local-only; exporting diagnostics is an explicit analyst action.

use serde::{Deserialize, Serialize};
use shared_types::now_ms;
use std::sync::{Arc, Mutex};

/// Initialise global tracing from `RUST_LOG` (default `info`).
/// Safe to call more than once; subsequent calls are no-ops (`try_init`).
pub fn init_tracing() {
    use tracing_subscriber::util::SubscriberInitExt;
    let filter = std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_string());
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .finish()
        .try_init();
}

/// Replace a home-directory prefix with `~` (log hygiene, PLAN §36).
pub fn redact_path(path: &str, home: &str) -> String {
    if !home.is_empty() && path.starts_with(home) {
        format!("~{}", &path[home.len()..])
    } else {
        path.to_string()
    }
}

/// Redact obvious secret shapes from free text destined for logs:
/// `sk-…` keys and `Bearer …` tokens become `***`.
pub fn redact_secrets(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = find_secret_start(rest) {
        out.push_str(&rest[..idx]);
        let tail = &rest[idx..];
        let end = tail.find(char::is_whitespace).unwrap_or(tail.len());
        out.push_str("***");
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

fn find_secret_start(s: &str) -> Option<usize> {
    let key = s.find("sk-").unwrap_or(usize::MAX);
    let bearer = s.find("Bearer ").map(|i| i + 7).unwrap_or(usize::MAX);
    match (key, bearer) {
        (usize::MAX, usize::MAX) => None,
        (k, b) if k <= b => Some(k),
        (_, b) => Some(b),
    }
}

/// Truncate long log fields deterministically (binary strings never flood logs).
pub fn truncate_for_log(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let kept: String = text.chars().take(max_chars).collect();
        format!("{kept}…[truncated {} chars]", text.chars().count() - max_chars)
    }
}

/// One audit-log row (persisted by `project-store`; PLAN App. F.2 `audit_log`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditEvent {
    /// Time (unix ms).
    pub at_ms: i64,
    /// Who acted (`analyst`, `mcp:<client>`, `ai`, `system`…).
    pub actor: String,
    /// Action name (tool/pass/command).
    pub action: String,
    /// Permission tier 0–5, when applicable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier: Option<u8>,
    /// Outcome: `allow`, `deny`, `ok`, `error`…
    pub decision: String,
    /// Structured detail (JSON). Must already be redacted by the caller.
    #[serde(default)]
    pub detail: serde_json::Value,
}

impl AuditEvent {
    /// Build an event stamped "now" with empty detail.
    pub fn new(actor: impl Into<String>, action: impl Into<String>, decision: impl Into<String>) -> Self {
        Self {
            at_ms: now_ms(),
            actor: actor.into(),
            action: action.into(),
            tier: None,
            decision: decision.into(),
            detail: serde_json::Value::Null,
        }
    }
    /// Attach a permission tier.
    pub fn with_tier(mut self, tier: u8) -> Self {
        self.tier = Some(tier);
        self
    }
    /// Attach structured detail.
    pub fn with_detail(mut self, detail: serde_json::Value) -> Self {
        self.detail = detail;
        self
    }
}

/// Audit destination seam. Implementations: in-memory (tests/shell),
/// SQLite (project-store, PHASE-01), future remote (never by default).
pub trait AuditSink: Send + Sync {
    /// Record one event.
    fn record(&self, event: &AuditEvent) -> Result<(), String>;
    /// Sink name for diagnostics.
    fn name(&self) -> &'static str;
}

/// In-memory audit sink (tests and ephemeral sessions). Bounded by caller.
#[derive(Clone, Default)]
pub struct MemoryAuditSink {
    events: Arc<Mutex<Vec<AuditEvent>>>,
}

impl MemoryAuditSink {
    /// New empty sink.
    pub fn new() -> Self {
        Self::default()
    }
    /// Snapshot of recorded events.
    pub fn events(&self) -> Vec<AuditEvent> {
        self.events.lock().map(|v| v.clone()).unwrap_or_default()
    }
    /// Number of recorded events.
    pub fn len(&self) -> usize {
        self.events.lock().map(|v| v.len()).unwrap_or(0)
    }
    /// Whether no events were recorded.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl AuditSink for MemoryAuditSink {
    fn record(&self, event: &AuditEvent) -> Result<(), String> {
        let mut guard = self
            .events
            .lock()
            .map_err(|_| "audit mutex poisoned".to_string())?;
        guard.push(event.clone());
        Ok(())
    }
    fn name(&self) -> &'static str {
        "memory"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_home_and_secrets() {
        assert_eq!(
            redact_path("/home/aniipid/proj/x.sqlite", "/home/aniipid"),
            "~/proj/x.sqlite"
        );
        assert_eq!(redact_path("/etc/hosts", "/home/x"), "/etc/hosts");
        let s = redact_secrets("key sk-abc123xyz end Bearer tok123 done");
        assert_eq!(s, "key *** end Bearer *** done");
    }

    #[test]
    fn truncates_long_text() {
        let long = "a".repeat(300);
        let t = truncate_for_log(&long, 10);
        assert!(t.starts_with("aaaaaaaaaa…"), "{t}");
        assert_eq!(truncate_for_log("short", 10), "short");
    }

    #[test]
    fn memory_sink_records() {
        let sink = MemoryAuditSink::new();
        sink.record(&AuditEvent::new("analyst", "project.create", "ok").with_tier(2))
            .expect("record");
        assert_eq!(sink.len(), 1);
        assert_eq!(sink.events()[0].tier, Some(2));
        assert_eq!(sink.name(), "memory");
    }
}
