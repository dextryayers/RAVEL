# RAVEL Threat Model v1 (PHASE-00 · TASK-00.04.001)

Scope: desktop app (Tauri shell + Rust core + Lit frontend), MCP server, AI subsystem,
plugin runtime, project files. Method: STRIDE per asset. Full revision is a PHASE-13 gate.

## Assets & trust boundaries

| Asset | Boundary crossed | Untrusted input |
|---|---|---|
| Project DB + artifacts | file → parser → core | **Binary files (hostile by default)** |
| Analyst annotations/types | core → graph/UI | AI/backend suggestions (never auto-applied over analyst facts) |
| MCP client sessions | external process → MCP server | Tool-call args, prompt-injection via binary strings/tool output |
| AI provider channel | core → network (opt-in) | Binary-derived context leaving the machine |
| Plugin code | plugin → host | WASM/native plugin (capability-gated) |
| Debug target process | sandbox → host OS | Target binary behaviour (second-order execution) |
| Credentials (API keys) | keystore → providers | Must never enter project DB/logs |

## STRIDE table (top threats → mitigations → phase/test)

| Threat | Mitigation | Phase · evidence |
|---|---|---|
| Spoofing MCP client | Loopback+token HTTP (opt-in), STDIO = local process trust, per-client trust config, audit actor field | 08 · tier/audit tests |
| Tampering via malformed binary | Bounded parsers, typed `LIMIT_EXCEEDED`, fuzzing, no `unsafe` without review | 02/13 · fuzz campaigns |
| Tampering via prompt injection (strings/comments) | `<binary-data>` fencing (PLAN App. H.2), tool output is data, T2+ approval server-side | 08/09 · injection eval cases |
| Repudiation of AI/tool actions | Append-only `audit_log` (actor, tier, decision) in every project | 01 schema · 08 tests |
| Information disclosure to LLM provider | Egress preview (what leaves), budgets, local-only mode, redaction in logs | 09 · disclosure UX tests |
| Information disclosure via logs/telemetry | Redact paths/strings by default; diagnostics bundle is analyst-exported | 01 telemetry · redaction tests |
| DoS (huge graph/binary/trace) | Per-layer hard caps (PLAN App. J.2), bounded scheduler/IPC, output-size limits | 01–08 · LIMIT tests |
| Elevation: plugin escape | WASM sandbox default (fuel/memory/time, no ambient FS/net); native = trusted+approved | 12 · escape suite |
| Elevation: sample execution | Single execution path: `sandbox-manager` behind consent; no other launch path exists in core (architecture test) | 10 · consent-gate tests |
| Elevation: WebView/IPC | Minimal Tauri capabilities, strict CSP (PLAN App. J.4), runtime payload validation | 01/06/13 · capability audit |

## Security invariants (release-gating)

1. Importing/opening a file executes **nothing** — verifiable by architecture test (no
   `Command::new` on target paths outside `sandbox-manager`/adapters).
2. Every T2+ MCP/AI action carries an audit row; denials too.
3. API keys live in OS keystore seam only; a grep-able CI check forbids key-shaped strings
   in fixtures/logs (PHASE-09).
4. Plugin FS/network defaults are deny; grant requires manifest capability + user approval.
5. Parser fuzz-smoke runs in CI from PHASE-02; long campaigns nightly from PHASE-13.
