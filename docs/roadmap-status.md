# Roadmap Status

| Phase | State | Evidence |
|---|---|---|
| PHASE-00 Discovery & architecture | ✅ Complete 2026-12-29 | `docs/requirements.md` (traceability), `docs/architecture/technology-evaluation.md`, `spikes.md`, `compatibility-matrix.md`, `competitive-analysis.md`, `risk-register.md`, `docs/security/threat-model.md`, `docs/legal/licence-report.md`, `docs/adr/0001–0012`, `GLOSSARY.md` |
| PHASE-01 Foundation & infrastructure | ✅ Complete 2026-12-29 | Workspace (23 manifests, boundary-checked), crates shared-types→app-services, project-store schema v1→v2 migrations, telemetry+audit+secret seam, bounded scheduler/event bus, Tauri shell + Lit frontend (typecheck/build green), CI workflow (fmt/clippy/test ×3 OS, cargo-deny, shell compile) |
| PHASE-02 Binary ingestion | ✅ Complete 2026-12-29 | binary-formats registry, ELF (symtab/dynsym/DWARF) / PE+COFF / Mach-O fat+thin / raw / ar-archive parsers over `object`, SHA-256 loader with caps, string extraction+entropy, golden fixtures (ELF/PE/Mach-O/COFF/raw) + malformed corpus + 600-case mutation fuzz-smoke (`crates/binary-loader/tests`), import flow end-to-end (shell dialog → service → store → inspector UI) |
| PHASE-03 Architecture & disassembly | ✅ Complete 2026-12-29 | architecture-core normalised model + registry, iced-x86 provider (16/32/64, Capstone-differential golden), Capstone AArch64/ARM-Thumb/RISC-V/MIPS/PPC providers, linear+recursive traversal, basic blocks, App. E.1-scored candidates persisted per run, assembly UI section (`docs/architecture/architecture-support.md` capability matrix) |
| PHASE-04…14 | Planned | `PLAN.md` §42 |

## PHASE-01 exit checklist

- [x] Cargo workspace + crate READMEs/contracts, toolchain 1.85.1 pin, deny.toml + boundary CI, build profiles (TASK-01.01)
- [x] Error taxonomy, tracing/audit, TOML config (+provider seam), event-system, task-scheduler (TASK-01.02)
- [x] rusqlite ADR-004, migration framework v1 (+v2 in PHASE-02), WAL/backup/integrity, pre-migration backups (TASK-01.03)
- [x] Tauri 2 shell + Vite/Lit hello with REAL typed IPC round-trip (ping/create/open/layout/pick), capabilities+CSP (TASK-01.04)
- [x] CI pipeline, CONTRIBUTING + crate template, bench harness skeleton + recorded baseline (TASK-01.05)

## PHASE-02 exit checklist

- [x] Detection sniffing (magic+structure), safe bounded load, hash/VA-RVA model, registry dispatch (02.01)
- [x] ELF32/64 sections/segments/symbols/imports/exports/relocations/entry/PIE + DWARF (gimli, DWARF5 line_strp) + golden/malformed fixtures (02.02)
- [x] PE headers/sections/imports/exports + COFF objects/archives; PDB recorded-as-note (02.03)
- [x] Mach-O 32/64 + fat slice selection + symbols/imports (02.04)
- [x] Raw loader (analyst base/arch), archive expansion, strings+entropy, fuzz-smoke harness (02.05)
- [x] UI: import flow, metadata inspector, sections view, unsupported-file typed state (02 UI)

## PHASE-03 exit checklist

- [x] Arch registry + provider trait, normalised Instruction/Operand/Flow, ABI tables, endian/mode model (03.01)
- [x] iced-x86 16/32/64 provider, Intel/GAS presentation formatters, info mapping, golden + Capstone-differential tests (03.02)
- [x] Capstone AArch64 + ARM/Thumb providers (explicit mode), golden tests (03.03)
- [x] Linear sweep, recursive traversal, block builder, reconciliation+confidence, pointer-table heuristics, E.1 candidates (03.04)
- [x] RISC-V (RV32/64+C), MIPS (delay-slot contract), PowerPC providers + capability matrix (03.05)

## Known caveats carried forward

1. Local machine lacks WebKitGTK 4.1 and rustfmt/clippy components →
   Tauri shell compiles in CI (not locally); formatting is hand-kept
   rustfmt-style and `cargo fmt --check` in CI is the gate. First CI run
   may flag residual formatting nits — run `cargo fmt --all` once a
   component-equipped toolchain is available.
2. `cargo-deny` is CI-run; not installed locally. MSRV pins: uuid ~1.19
   (newer needs rustc 1.89); gimli 0.31 / object 0.36 fit 1.85.
3. rmcp + Dockview code spikes remain PHASE-08/PHASE-06 entry work
   (ADR-0005/0006, recorded in spikes.md).
4. Capstone engines are built per decode (`!Send`, workspace forbids
   unsafe): correct but slower on huge binaries — bulk-decode caching
   is the PHASE-04 optimisation candidate (baselines in
   `benchmarks/results/phase-02-03-baseline-2026-12-29.json`).
5. LE MIPS/PPC and mixed ARM/Thumb region tracking: honest unsupported /
   explicit-mode states (see architecture-support.md).
6. History note: commit `b59c97d` ("hhhhhhmmmm") is a manual snapshot by
   the user mid-PHASE-03; subsequent commits restore task-scoped messages.
