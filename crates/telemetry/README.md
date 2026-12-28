# telemetry

Tracing init, log redaction (`redact_path`/`redact_secrets`/`truncate_for_log`), `AuditEvent`,
and the `AuditSink` seam (`MemoryAuditSink` here; SQLite sink in `project-store`).

**Depends on:** shared-types, tracing(-subscriber), serde(_json). Local-only by construction:
nothing in this crate opens a network socket.
