# PHASE-12/13 Acceptance Evidence

## Delivered foundations

| Area | Evidence | State |
|---|---|---|
| Plugin manifest policy | `plugin-api` validation and `plugin-runtime` staging | Verified |
| Capability approval | requested/effective intersection and native approval gate | Verified |
| Plugin limits | fuel, memory, timeout, completion failure transitions | Verified |
| Automation policy | allowlist, filesystem/network deny defaults, output cap, redaction | Verified |
| Performance budgets | deterministic p95, passed/exceeded/unavailable, truncation disclosure | Verified |
| Security posture | check IDs, severity ordering, redacted evidence, not-assessed state | Verified |
| Plugin Manager UI | pre-trust capability preview and unavailable runtime state | Verified |
| Engineering Health UI | performance/security/reliability/matrix views without fabricated metrics | Verified |

## Verification commands

- `cargo test -p plugin-runtime --all-targets`
- `cargo test -p scripting --all-targets`
- `cargo test -p performance-core --all-targets`
- `cargo test -p security-audit --all-targets`
- `cargo test --workspace --exclude ravel-tauri-app --all-targets`
- `python3 scripts/check_boundaries.py`
- `npm run typecheck && npm run build` in `frontend`

## Explicit non-claims

- Wasmtime guest execution is not claimed until a pinned engine and host
  integration are compiled and exercised in CI.
- Native trusted plugins are not claimed as safe or portable; only the approval
  and policy seam is implemented.
- Python process execution is not claimed; the scripting crate is an injected
  runner contract with policy enforcement and redaction.
- Cross-platform release gates, fuzz campaigns, dependency licence re-audit,
  and crash-recovery drills remain required PHASE-13 work.
- No performance percentage is reported without a named corpus and collected
  samples.

## Remaining exit work

1. Pin and integrate a Wasmtime component engine after toolchain/CI validation.
2. Add real host probes and fixture runners for Linux, macOS, and Windows.
3. Publish benchmark, differential-accuracy, fuzz, and recovery artifacts.
4. Wire backend reports to IPC and persist audit/report history.
