# Technology Evaluation (PHASE-00 · TASK-00.02.001–007)

Method: upstream docs/crates.io verification (2026-12-29) + executed spikes where marked ✅.
Versions below are the **initial workspace pins** (Cargo `>=`/npm `^` ranges recorded in
manifests, exact resolution in lockfiles). Re-verify at each phase gate — never upgrade blindly.

## Rust libraries — decisions

| Candidate | Verdict | Evidence / rationale |
|---|---|---|
| `object` 0.36 (MIT/Apache-2.0) | ✅ **Adopt, PHASE-02 primary parser** | Spike `docs/architecture/spikes.md`: parses host ELF, garbage → typed error. Unified ELF/PE/Mach-O/COFF API. |
| `goblin` | Rejected (fallback kept) | Overlaps `object`; two parser models = two truths. Revisit only for archive formats `object` handles poorly. |
| `iced-x86` 1.22 (MIT) | Adopt PHASE-03 (x86 decoder) | Rust-native, encoder+decoder+instruction-info; docs.rs verified. |
| Capstone (`capstone` crate) | Adopt PHASE-03 (ARM/RISC-V/MIPS/PPC) | Broad arch coverage; C build cost isolated in `architecture-*` crates. |
| `gimli` / `addr2line` | Adopt PHASE-02 (DWARF) | ⚠️ Latest gimli MSRV may exceed 1.85 — pin compatible release or bump toolchain in PHASE-02 (recorded in spikes.md). |
| `petgraph` 0.8 | Adopt PHASE-04 (in-memory CFG) | Mature algorithm set; persistence stays in `program-graph` over SQLite. |
| `serde`/`serde_json`, `thiserror` 2, `tracing` | Adopt PHASE-01 | Ubiquitous; typed errors per PLAN App. B.4. |
| `tokio` 1 (rt-multi-thread, sync, time) | Adopt PHASE-01 | Event/scheduler seams. Tauri runtime interplay tested PHASE-01 (single runtime owned by services; see spike note). |
| `rusqlite` 0.32 + `bundled` (MIT) | ✅ **Adopt PHASE-01 (ADR-0004)** | Spike is `project-store` itself: migrations + WAL tests green. Short transactions on scheduler threads; `sqlx` async pool + compile-time macros = weight without benefit at v1 scale. |
| `uuid` 1 (v4, serde) | Adopt PHASE-01 | ID newtypes in `shared-types`. |
| `rmcp` 3.17.1 (docs.rs verified) | Adopt PHASE-08 (ADR-0005), ⚠️ code spike pending | Official Rust MCP SDK: `server`+`transport-io`+`transport-streamable-http-server` features exist. MSRV/feature surface to confirm with code spike at PHASE-08 entry (may require toolchain bump). |
| `wasmtime` | Adopt PHASE-12 only | Component-model churn; isolated in `plugin-runtime`. No Phase-01 dependency. |

## Frontend libraries — decisions

| Candidate | Verdict | Evidence |
|---|---|---|
| Lit 3 (BSD-3) | ✅ Adopt PHASE-01 shell | Web Components fit Tauri; strict TS contracts. |
| Vite 6 + TypeScript 5 | ✅ Adopt PHASE-01 | Tauri dev/build standard; Node 20 verified locally. |
| Tauri 2 (`tauri` 2.x, `@tauri-apps/api` ^2, plugin-dialog ^2) | ✅ Adopt PHASE-01 | Stable 2.x line verified upstream (2.12/2.13 releases exist 2026). Local build needs WebKitGTK 4.1 dev libs — absent on this dev machine → shell excluded from Cargo default-members, built in CI with deps installed. |
| Dockview (vanilla TS, `dockview` pkg) | Adopt PHASE-06, ⚠️ code spike pending | Official docs confirm framework-agnostic core. Hosting Lit elements + popouts proven at PHASE-06 entry spike (TASK-00.02.006 deferred with entry criteria, spikes.md). |
| CodeMirror 6 | Adopt PHASE-07 | PLAN ADR-0011. |
| Sigma.js + Graphology | Adopt PHASE-07 | WebGL large-graph rendering (ADR-0007). |
| Monaco / React / PixiJS / WebGPU | ❌ Rejected for v1 | Redundant or unmeasurable need (PLAN §11.2). |

## Toolchain pins (PHASE-01)

- Rust **1.85.1** (`rust-toolchain.toml`), workspace `rust-version = "1.85"`, edition 2021.
  Rationale: matches verified dev environment; PHASE-02 (gimli) and PHASE-08 (rmcp) may bump
  with an ADR note + CI matrix update — bumping is a deliberate, recorded act.
  Note: `uuid` is pinned to `~1.19.0` because newer 1.x releases require rustc ≥ 1.89;
  the pin moves together with any toolchain bump.
- Node **20 LTS** (`frontend/.nvmrc` = `20`; CI uses 20.x), npm lockfile committed.
  Resolved PHASE-01 pins (from `package-lock.json`, not memory): Lit 3.3.3, Vite 6.4.6,
  TypeScript 5.9.3, `@tauri-apps/api` 2.13.0, `@tauri-apps/cli` 2.13.1.

## UI/UX research input (ui-ux-pro-max, adapted)

Ran the `ui-ux-pro-max` skill for this desktop tool: design-system search returned a dark,
high-contrast direction (JetBrains Mono/IBM Plex Sans pairing is compatible with PLAN App. I
mono/sans split) but an irrelevant landing-page pattern — **pattern rejected**, style guidance
kept where it agrees with PLAN §32/App. I (visible focus rings, keyboard operability, semantic
buttons, reduced-motion). PLAN token values remain normative; the skill's mobile-only rules
(safe areas, touch targets) do not apply to this desktop workstation. Full notes:
`docs/architecture/ui-research.md`.
