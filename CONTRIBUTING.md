# Contributing to RAVEL

RAVEL is an AI-native reverse-engineering workstation in Rust + Tauri 2 +
Lit/TypeScript (PLAN.md ADR-0001 — the stack is not negotiable without an
ADR). This file covers the engineering standards every change must meet;
`PLAN.md` is the architecture source of truth.

## Setup

```bash
rustup toolchain install 1.85.1   # pinned in rust-toolchain.toml
node >= 20                        # pinned in frontend/.nvmrc
cargo test                        # core crates (shell excluded locally w/o WebKitGTK)
cd frontend && npm ci && npm run build && npm run typecheck
```

The Tauri shell (`desktop/tauri-app`) needs WebKitGTK 4.1 dev libraries on
Linux (see `docs/architecture/compatibility-matrix.md`); CI compiles it on
all three OSes regardless.

## Standards (CI-enforced)

- **Format/lint:** `cargo fmt --all` clean; `cargo clippy -- -D warnings`
  clean (workspace lints: no `unsafe`, no stray `unwrap`/`expect` outside
  tests).
- **Boundaries:** crate dependency rules live in
  `scripts/check_boundaries.py` — domain crates never depend on Tauri,
  vendor adapters, or LLM providers. A must-fail CI check, not advice.
- **Errors:** typed `RavelError` in domain code; `ApiError` wire DTOs at
  seams (PLAN App. B.4). No swallowed errors, no `anyhow` leakage.
- **Licences/supply chain:** `cargo deny check` + `npm audit` gate CI.
  New dependencies need a licence entry in `docs/legal/licence-report.md`
  and a `deny.toml` allowlist justification.
- **Frontend:** strict TypeScript; every IPC payload runtime-validated
  (`frontend/src/contracts/dto.ts` guards). No `any`, no direct
  `invoke()` outside `services/ipc-client.ts`, no fake UI states.

## Definition of done (PLAN §37/§44)

Implemented · tests for new behaviour · error paths handled · docs updated
(crate README/rustdoc, component contract) · UI wired to real backend
where applicable · security review for parser/executor/MCP/plugin surfaces
· acceptance evidence (test/bench output) recorded in the PR.

## Creating a crate

Copy `docs/crate-template.md`. New crates must join the workspace
explicitly, declare which side of each seam they sit on, and pass the
boundary check. Empty/speculative crates are forbidden (PLAN §14.1).

## Commits

Small, task-scoped commits referencing PLAN task IDs where applicable
(e.g. `phase01: project-store pre-migration backups (TASK-01.03.003)`).
Update `docs/roadmap-status.md` when a phase/subphase exit changes.

## Security ground rules

- Imported binaries **never** execute automatically. The only execution
  path is the consent-gated sandbox (PHASE-10).
- Secrets live in the OS keystore/env seam (`telemetry::SecretStore`) —
  never in project DBs, config files, logs, or fixtures.
- Fixture binaries must be licence-clean (self-built or CI-generated).
