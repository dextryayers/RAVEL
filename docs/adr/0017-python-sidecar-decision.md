# ADR-0017 — Python automation via subprocess sidecar (not PyO3)

- Status: Accepted (PLAN-C-CPP NCC-10.01 spike outcome)
- Date: 2026-12-30
- Builds on: ADR-0013 (native boundaries), PLAN-1 PHASE-13/17.

## Context

PLAN-C-CPP NCC-10 requires a Python automation surface with MCP parity.
Two shapes were considered: (A) PyO3 in-process embedding, (B) a stdlib
Python client talking line-delimited JSON-RPC to the existing
`ravel-mcp` subprocess.

## Decision

**Option B: subprocess sidecar.** The Python library
(`python/ravel_client.py`, stdlib-only) speaks MCP to `ravel-mcp` over
stdio; all policy (tiers, approvals, audit, output caps) stays in the
Rust server exactly as for any MCP client.

Rationale:

1. **Isolation.** A crashing or malicious script kills only its own
   process; the Rust service and its SQLite state are never in-process
   with analyst code. PyO3 would put arbitrary Python bytecode inside
   the trusted binary's address space.
2. **Reuse.** The sidecar reuses the transport hardened in PHASE-13
   (bounded 1 MiB lines with frame resync) and the tier/approval gates
   proven by MCP tests — no second policy implementation to drift.
3. **Packaging.** No CPython ABI coupling: the library runs on any
   CPython ≥ 3.9 stdlib install and needs no compiled extension per
   OS/arch matrix cell.
4. **Auditability.** Every Python-initiated call traverses the same
   server-side audit path as MCP clients.

## Consequences / revisit triggers

- In-process latency (subprocess pipe per call) is accepted; bulk
  workflows should batch by tool rather than call per byte.
- The `scripting` crate policy host remains the seam for *host-run*
  scripts (allowlist/caps/redaction); the Python client is for
  *analyst-driven* automation from their own environment. Conflating
  the two is out of scope.
- Revisit PyO3 only if a measured workflow shows pipe overhead is the
  bottleneck *and* a threat review accepts in-process execution.
- OS-level sandboxing of the sidecar process itself (seccomp/Job
  Objects/sandbox-exec) remains NCC-10.03 future work; the client
  library makes no sandbox claim today.

## Evidence

- `python/test_ravel_client.py`: 9 tests (8 fake-transport unit +
  1 env-gated live smoke). Live smoke verified against the built
  `ravel-mcp` binary in this session: initialize handshake, exact
  8-tool registry, spec-correct `inputSchema` with the 4096 cap.
- Parity table: `docs/architecture/mcp-python-parity.md`.
