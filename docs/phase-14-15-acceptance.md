# PHASE-14/15 Acceptance Evidence

## Scope recorded

PHASE-14/15 are recorded as **foundations delivered**, not as production
release completion. The code proves deterministic policy and UI contracts
locally. It does not prove signed platform packages, notarisation, updater
transport, or execution on Linux/Windows/macOS release runners.

## Delivered evidence

| Area | Evidence | State |
|---|---|---|
| Release candidate policy | Mandatory unavailable/failed gates block promotion; valid waivers are visible; expired waivers block | Verified in `release-engineering` |
| Artifact policy | Beta/stable promotion requires verified signatures; malformed digests and unsafe provenance are rejected | Verified |
| Update selection | Same channel/platform, signed where required, and strictly newer version only | Verified |
| Rollback contract | Rollback requires a lower target plus actor/reason provenance | Verified type contract |
| Support bundle | Bounded entries/bytes, secret/path redaction, deterministic SHA-256, tamper rejection, traversal rejection | Verified |
| Case bundle | Mandatory provenance, deterministic ordering, duplicate/oversized rejection, redaction, JSON round-trip | Verified in `case-bundle` |
| Case integrity | Schema mismatch and canonical digest mismatch fail verification | Verified |
| Case persistence | Save writes verified JSON atomically under project `exports/cases/`; load re-verifies integrity; traversal-shaped case ids are rejected | Verified in `app-services` |
| Service facade | Release snapshot remains unavailable without evidence; onboarding reports real project state; case preview requires an open project and is non-persisted | Verified in `app-services` |
| IPC | Typed release/onboarding/case-preview DTOs and guards; thin Tauri translation commands | Frontend verified; Tauri compile remains CI/toolchain-gated locally |
| UI | Release Center, First Run, and Evidence Cabinet with native controls, visible focus, disabled unproven actions, and explicit unavailable states | Typecheck/build verified |
| Operations docs | Release runbook, user guide, and support policy define handoff, rollback, redaction, channels, and acceptable use | Recorded |

## Verification run

Recorded on 2026-12-29 from `/home/aniipid/Coding/RAVEL`:

- `cargo test --workspace --exclude ravel-tauri-app --all-targets` — passed.
- Focused new-policy coverage included:
  - `release-engineering`: 4 gate/update tests plus 3 support-bundle tests.
  - `case-bundle`: 3 export/import/integrity tests.
  - `app-services`: 9 tests, including the 3 new PHASE-14/15 service tests.
- `python3 scripts/check_boundaries.py` — passed with 52 manifests checked.
- `npm run typecheck && npm run build` in `frontend` — passed; Vite
  transformed 59 modules and produced the production bundle.
- `git diff --check` — passed for the recorded batches.

## Explicit non-claims

- No Linux `.deb`/AppImage, Windows installer, or macOS DMG is claimed signed,
  notarised, installed, upgraded, or uninstalled from this local evidence.
- No updater download, signature verification service, or rollback execution
  is claimed; the policy and audit records are implemented, transport is not.
- The case preview alone is in-memory (`persisted=false`). Save now writes one
  verified JSON file under the open project's `exports/cases/` directory;
  choosing an arbitrary export path through a file picker remains unimplemented.
- AI provider setup is `not_assessed`; no sample project is bundled or claimed.
- Cross-platform release gates, reproducible-build proof, SBOM publication,
  and beta feedback remain PHASE-13/14 exit work.

## Remaining exit work

1. Run the Tauri shell compile and full matrix in CI with the pinned newer
   toolchain and platform WebView dependencies.
2. Inject real artifact-store, signer-verifier, clock, and updater transports
   behind the existing seams.
3. Publish signed artifacts, hashes, SBOM, install/upgrade/uninstall evidence,
   and rollback drill results.
4. Add an arbitrary-path export picker and schema-migration corpus for saved
   case bundles (project-local save/load under `exports/cases/` already works).
5. Add a compatibility corpus for case-bundle schema revisions and support
   bundle redaction drills.
