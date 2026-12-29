# PHASE-12/13 Plugin and Hardening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a deny-by-default plugin/automation foundation and measurable performance, security, and reliability surfaces for RAVEL without claiming untested runtime execution or platform coverage.

**Architecture:** Keep `plugin-api` as the stable manifest contract and add a policy-only `plugin-runtime` seam that validates packages, intersects requested capabilities with analyst approval, enforces resource admission, and records lifecycle/audit events. Add `performance-core` and `security-audit` as pure bounded engines; connect their reports to Lit panels and command-palette navigation. External Wasmtime/native/script execution remains injected behind traits so tests cannot accidentally execute untrusted code.

**Tech Stack:** Rust workspace crates, serde/TOML contracts, strict TypeScript, Lit, existing RAVEL stores/IPC conventions, no React.

**Spec:** `PLAN.md` PHASE-12/13, §30 lifecycle, §34 budgets, §37 differential/fixture gates, §43 release gates.

## Global Constraints

- Every capability defaults to deny and every native-trusted plugin requires explicit analyst approval.
- Plugin manifests and automation input are untrusted data; validate and bound before persistence or execution.
- No production path may execute a process, Wasm module, or Python script during this slice.
- Every report must disclose unavailable, unassessed, truncated, and synthetic-test states.
- Commit after at most three changed files, in `/home/aniipid/Coding/RAVEL`.
- Rust APIs use typed `Result`; frontend parsing uses `unknown` narrowing and strict TypeScript.

## Review Focus

- A requested capability must never become effective without exact approval; test requested/effective/denied combinations in `plugin-runtime`.
- A malformed or oversized package/script must fail before filesystem or executor access; test size, traversal, duplicate identity, and invalid limits.
- A stopped or timed-out execution must become a terminal lifecycle state with an audit event; test repeated stop and timeout paths.
- A performance budget must distinguish measured, unavailable, and exceeded; test missing measurements and deterministic aggregation.
- A security report must not call an untested backend safe; test explicit `not_assessed` output and redaction of secret/path details.

---

### Task 1: Plugin runtime policy and lifecycle

**Files:**
- Create: `crates/plugin-runtime/Cargo.toml`
- Create: `crates/plugin-runtime/src/lib.rs`
- Modify: `Cargo.toml`

**Interfaces:**
- Consumes: `plugin_api::PluginManifest`, `Capabilities`, `PluginLimits`.
- Produces: `PluginRecord`, `EffectiveCapabilities`, `PluginLifecycle`, `PluginHost`, `PluginExecutor`, `PluginAuditEvent`.

- [ ] Write failing lifecycle, capability-intersection, path-bound, and timeout-admission tests.
- [ ] Implement manifest/package validation, install staging identity, approval tokens, lifecycle transitions, and executor seam.
- [ ] Run `cargo test -p plugin-runtime --all-targets`.
- [ ] Commit the three files.

### Task 2: Automation scripting contract

**Files:**
- Create: `crates/scripting/Cargo.toml`
- Create: `crates/scripting/src/lib.rs`
- Modify: `Cargo.toml`

**Interfaces:**
- Consumes: MCP-like bounded requests and an injected `ScriptRunner`.
- Produces: `ScriptRequest`, `ScriptPolicy`, `ScriptRun`, `ScriptLog`, redacted audit output.

- [ ] Write failing tests for allowlisted commands, denied filesystem/network, output caps, cancellation, and secret redaction.
- [ ] Implement policy-only runner seam; no shell/Python process launch.
- [ ] Run package tests and boundary checker.
- [ ] Commit the three files.

### Task 3: Performance budgets and measurement reports

**Files:**
- Create: `crates/performance-core/Cargo.toml`
- Create: `crates/performance-core/src/lib.rs`
- Modify: `Cargo.toml`

**Interfaces:**
- Produces: `PerformanceBudget`, `Measurement`, `BudgetStatus`, `PerformanceReport`, deterministic aggregation.

- [ ] Write failing tests for pass/fail/unavailable/truncated measurements and percentile aggregation.
- [ ] Implement bounded measurement ingestion and report serialization.
- [ ] Run package tests.
- [ ] Commit the three files.

### Task 4: Security audit checks

**Files:**
- Create: `crates/security-audit/Cargo.toml`
- Create: `crates/security-audit/src/lib.rs`
- Modify: `Cargo.toml`

**Interfaces:**
- Consumes: declarative `AuditInput`.
- Produces: `SecurityReport` with check IDs, severity, status, evidence locator, remediation, and disclosure.

- [ ] Write failing tests for denied defaults, redaction, not-assessed platform checks, and severity ordering.
- [ ] Implement pure checks for plugin, MCP, sandbox, IPC, parser, and dependency posture.
- [ ] Run package tests and boundary checker.
- [ ] Commit the three files.

### Task 5: Plugin Manager UI

**Files:**
- Create: `frontend/src/panels/plugin-manager.ts`
- Modify: `frontend/src/shell/workspace-view.ts`
- Modify: `frontend/src/shell/command-palette.ts`

**Interfaces:**
- Consumes: workspace navigation and `uiStore` logging.
- Produces: keyboard-visible plugin inventory, permission review, lifecycle state, and honest runtime availability.

- [ ] Add accessible panel with pre-trust capability matrix, approval dialog, disabled execution state, and audit timeline.
- [ ] Register the view and commands.
- [ ] Run frontend typecheck/build.
- [ ] Commit the three files.

### Task 6: Engineering health UI

**Files:**
- Create: `frontend/src/panels/engineering-health.ts`
- Modify: `frontend/src/shell/workspace-view.ts`
- Modify: `frontend/src/shell/command-palette.ts`

**Interfaces:**
- Consumes: no synthetic metrics; renders explicit measurement states.
- Produces: performance budgets, security posture, reliability checks, and platform-matrix views.

- [ ] Add accessible tabs for Performance, Security, Reliability, and Matrix.
- [ ] Display unavailable/not-assessed/exceeded states without fabricated percentages.
- [ ] Run frontend typecheck/build.
- [ ] Commit the three files.

### Task 7: SDK/examples and acceptance documentation

**Files:**
- Create: `docs/plugins/sdk-v1.md`
- Create: `docs/phase-12-13-acceptance.md`
- Modify: `docs/roadmap-status.md`

- [ ] Document manifest semver policy, capability lifecycle, injected executor boundary, and three example plugin shapes.
- [ ] Record executed evidence, known gaps, and non-claims for Phase 12/13.
- [ ] Update roadmap only with verified partial/complete statuses.
- [ ] Commit the three files.

### Final verification

- [ ] Run `cargo test --workspace --exclude ravel-tauri-app --all-targets`.
- [ ] Run `python3 scripts/check_boundaries.py`.
- [ ] Run `npm run typecheck && npm run build` in `frontend`.
- [ ] Run `git status --short` and confirm the working tree is clean.
- [ ] Report any Tauri/toolchain or external-runtime blockers explicitly.
