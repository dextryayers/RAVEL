# Roadmap Status

| Phase | State | Evidence |
|---|---|---|
| PHASE-00 Discovery & architecture | ✅ Complete 2026-12-29 | `docs/requirements.md`, `docs/architecture/technology-evaluation.md`, `docs/architecture/spikes.md`, `docs/architecture/compatibility-matrix.md`, `docs/security/threat-model.md`, `docs/legal/licence-report.md`, `docs/architecture/benchmark-plan.md`, `docs/adr/0001–0012`, `GLOSSARY.md` |
| PHASE-01 Foundation & infrastructure | 🚧 In progress | Workspace, crates, store, shell, CI (this commit series) |
| PHASE-02…14 | Planned | `PLAN.md` §42 |

## PHASE-00 exit checklist

- [x] Requirements catalogue (REQ-G1…G12, NFR-G1…G5) — `docs/requirements.md`
- [x] Technology evaluation with pinned initial versions — `technology-evaluation.md`
- [x] Spikes: object ✅ executed · rusqlite ✅ (project-store) · rmcp ⚠️ docs-verified, code spike owned by PHASE-08 · Dockview ⚠️ docs-verified, code spike owned by PHASE-06
- [x] ADR-0001…0012 ratified
- [x] Threat model v1 + licence report
- [x] Compatibility matrix (provisional) + reference hardware profiles
- [x] Benchmark/fixture plan (no numbers invented)

## Known caveats carried into PHASE-01+

1. Local machine lacks WebKitGTK 4.1 → Tauri shell builds in CI, not locally; excluded from
   Cargo default-members with the reason documented in root `Cargo.toml`.
2. Reflogs in this clone are disabled (`core.logAllRefUpdates=false`) because `.git/logs`
   is root-owned from an earlier automated commit; run `sudo chown -R $USER .git` once to
   restore normal reflog behaviour. History itself is intact.
3. gimli/rmcp MSRV vs pinned Rust 1.85.1 → decisions owned by PHASE-02/08 entry spikes.
