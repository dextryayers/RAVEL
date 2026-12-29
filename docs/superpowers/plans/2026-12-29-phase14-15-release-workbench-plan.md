# PHASE-14/15 Release and Analyst Workbench Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build verifiable release-engineering and evidence-first analyst operations foundations for PHASE-14 and the newly defined PHASE-15.

**Architecture:** Add pure Rust policy crates with injected verifier/store seams, then expose only typed DTOs to the thin Tauri shell and Lit UI. Keep real signing, notarisation, updater transport, and platform execution outside the core until CI runners provide evidence.

**Tech Stack:** Rust workspace crates, serde/JSON/TOML contracts, Tauri 2 translation commands, strict TypeScript, Lit, existing RAVEL design tokens and IPC conventions.

**Spec:** `PLAN.md` PHASE-14, new PHASE-15 entry, and `docs/superpowers/specs/2026-12-29-phase14-15-design.md`.

## Global Constraints

- Maximum three changed files per commit.
- No unsigned artifact may be accepted for beta/stable promotion.
- No unavailable or unassessed probe may be rendered as passed.
- No filesystem, network, updater, signer, or process IO in pure policy tests.
- All exports are bounded, deterministic, redactable, and versioned.
- Existing Tauri + Lit + strict TypeScript architecture remains unchanged.

## Review Focus

- Stable promotion with an unavailable mandatory gate must fail without a
  signed waiver; test in `release-engineering`.
- A lower-version or wrong-channel update must never be selected; test update
  policy with real records.
- Hash/signature/path fields containing secrets must be redacted or rejected;
  test artifact and support manifests.
- Case export with duplicate IDs, oversized evidence, or incompatible schema
  must fail before serialization; test `case-bundle`.
- UI must not enable release/export actions when backend evidence is absent;
  test typed state rendering and command routing.

---

### Task 1: PHASE-14 release policy core

**Files:**
- Create: `crates/release-engineering/Cargo.toml`
- Create: `crates/release-engineering/src/lib.rs`
- Modify: `Cargo.toml`

**Interfaces:**
- Produces `ReleaseCandidate`, `ArtifactRecord`, `GateResult`,
  `UpdatePolicy`, `RollbackRecord`, and typed `ReleaseError`.
- Injected traits: `ArtifactVerifier`, `ArtifactStore`, `ReleaseClock`.

- [ ] Write failing tests for mandatory-gate evaluation, explicit waiver
  expiry, stable signature requirements, monotonic update selection, and
  rollback provenance.
- [ ] Run `cargo test -p release-engineering --all-targets` and confirm the
  new tests fail for missing types/behavior.
- [ ] Implement bounded records, deterministic ordering, and fail-closed
  promotion/update policy without IO.
- [ ] Re-run package tests and commit only the three task files.

### Task 2: PHASE-14 support bundle contract

**Files:**
- Modify: `crates/release-engineering/src/lib.rs`
- Create: `crates/release-engineering/tests/support_bundle.rs`
- Modify: `docs/phase-14-15-acceptance.md`

- [ ] Write failing tests for byte/count caps, secret/path redaction,
  deterministic manifest hashes, and explicit truncated disclosures.
- [ ] Implement `SupportBundleManifest::from_records` and
  `SupportBundleManifest::verify`.
- [ ] Run package tests and update acceptance evidence with actual output.
- [ ] Commit exactly these three files.

### Task 3: PHASE-15 case-bundle domain

**Files:**
- Create: `crates/case-bundle/Cargo.toml`
- Create: `crates/case-bundle/src/lib.rs`
- Modify: `Cargo.toml`

- [ ] Write failing tests for evidence provenance, duplicate IDs, ordering,
  bounded claims, redaction, schema mismatch, and integrity verification.
- [ ] Implement immutable evidence entries, notebook revisions, export/import
  manifests, and canonical integrity checks.
- [ ] Run `cargo test -p case-bundle --all-targets` and commit the three files.

### Task 4: PHASE-14/15 release and case IPC DTOs

**Files:**
- Modify: `crates/app-services/src/lib.rs`
- Modify: `desktop/tauri-app/src/lib.rs`
- Modify: `frontend/src/services/ipc-client.ts`

- [ ] Add typed read-only service methods for release status, onboarding
  capability probe, and case-bundle preview.
- [ ] Add thin Tauri commands that only translate DTOs and preserve typed
  errors; no shell policy logic.
- [ ] Add strict frontend IPC request/response types with `unknown` narrowing.
- [ ] Run Rust package tests and frontend typecheck; commit three files.

### Task 5: Release Center and onboarding UI

**Files:**
- Create: `frontend/src/panels/release-center.ts`
- Create: `frontend/src/panels/onboarding-panel.ts`
- Modify: `frontend/src/shell/workspace-view.ts`

- [ ] Add release gate table, channel selector, signature state, rollback
  disclosure, and disabled actions for unavailable evidence.
- [ ] Add first-run onboarding with real backend state, project open/create
  actions, optional AI setup, and backend-unavailable recovery text.
- [ ] Register both panels in workspace routing; run frontend typecheck/build.
- [ ] Commit these three files.

### Task 6: Evidence cabinet UI and command routing

**Files:**
- Create: `frontend/src/panels/evidence-cabinet.ts`
- Modify: `frontend/src/stores/workspace-store.ts`
- Modify: `frontend/src/shell/command-palette.ts`

- [ ] Add evidence list/detail, provenance labels, confidence states,
  export-preview disclosure, and keyboard-visible selection.
- [ ] Add `release`, `onboarding`, and `evidence` workspace IDs without
  invalid persisted layouts.
- [ ] Register commands and run frontend typecheck/build.
- [ ] Commit these three files.

### Task 7: Release and operations documentation

**Files:**
- Create: `docs/release/runbook.md`
- Create: `docs/user-guide.md`
- Create: `docs/support-policy.md`

- [ ] Document reproducible-build inputs, signing/notarisation handoff,
  updater rollback, channel policy, support bundle redaction, and acceptable
  use.
- [ ] Include explicit local limitations and CI evidence requirements.
- [ ] Run documentation link/path checks and commit three files.

### Task 8: Define PHASE-15 operational gates

**Files:**
- Modify: `PLAN.md`
- Modify: `docs/roadmap-status.md`
- Modify: `docs/phase-14-15-acceptance.md`

- [ ] Add PHASE-15 objective, subphases, tasks, risks, security, performance,
  acceptance, and exit criteria to `PLAN.md`.
- [ ] Record only verified partial states in roadmap and acceptance docs.
- [ ] Run boundary check, full Rust tests, frontend typecheck/build, and commit.

### Final verification

- [ ] Run `cargo test --workspace --exclude ravel-tauri-app --all-targets`.
- [ ] Run `python3 scripts/check_boundaries.py`.
- [ ] Run `npm run typecheck && npm run build` in `frontend`.
- [ ] Run `git diff --check` and verify the working tree is clean.
- [ ] Report blocked Tauri/signing/notarisation/updater evidence explicitly.
