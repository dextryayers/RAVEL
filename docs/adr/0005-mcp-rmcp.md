# ADR-0005 — MCP server on official `rmcp` SDK

- **Status:** Accepted (2026-12-29); ⚠️ code spike pending at PHASE-08 entry (see spikes.md SPIKE-3)
- **Context:** MCP is first-class (PLAN §24): STDIO + optional Streamable HTTP, tools/resources/
  prompts, version negotiation, progress/cancellation. Candidates: `rmcp` (official Rust SDK),
  hand-rolled JSON-RPC, non-Rust sidecar server.
- **Decision:** Use `rmcp` (docs-verified 3.17.1: server + STDIO + Streamable HTTP transports,
  tool/prompt macros). All RAVEL-side contracts (tool registry, tiers, pagination) live in
  `mcp-protocol` so the SDK is replaceable. Permission tiers T0–T5 are enforced in
  `app-services`, never delegated to the client or SDK.
- **Consequences:** (+) spec alignment maintained upstream; OpenCode interop tested against a
  real client in PHASE-08. (−) SDK MSRV/churn risk — mitigated by the seam and by pinning.
- **Revisit trigger:** rmcp lags the pinned MCP spec revision on negotiation/transports, or its
  MSRV forces an unplanned toolchain bump → hand-roll transports behind `mcp-protocol`.
