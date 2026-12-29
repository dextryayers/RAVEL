# RAVEL

**RAVEL** is an AI-native, cross-platform reverse-engineering workstation: load a binary —
never execute it by default — and understand it through disassembly, recovered functions and
cross-references, control/data-flow graphs, pseudocode with provenance, an evidence-based AI
investigator, and a first-class MCP server for external AI agents (e.g. OpenCode).

Full blueprint: [`PLAN.md`](PLAN.md) (v1.1 — §1–50 + Appendices B–K with concrete schemas,
contracts, algorithms, and budgets). Phase execution order and status are tracked in
[`docs/roadmap-status.md`](docs/roadmap-status.md).

## Stack (non-negotiable per PLAN.md ADR-001)

- **Rust** — core: parsers, disassembly, IR, static analysis, knowledge graph, MCP server, plugins
- **Tauri 2** — desktop shell, typed IPC, capabilities/CSP security boundary
- **Lit + strict TypeScript + Vite** — frontend Web Components (no React)

## Status

| Phase | State |
|---|---|
| PHASE-00 Discovery & architecture | ✅ Complete (see `docs/`) |
| PHASE-01 Foundation & infrastructure | ✅ Complete (workspace, store, shell+frontend, CI) |
| PHASE-02 Binary ingestion & formats | ✅ Complete (ELF/PE/Mach-O/raw/archives, strings, DWARF) |
| PHASE-03 Architecture & disassembly | ✅ Complete (x86/ARM/RISC-V/MIPS/PPC, traversal, candidates) |
| PHASE-04…14 | Planned in PLAN.md §42 |

## Build (PHASE-01)

```bash
cargo test --workspace          # core crates (Tauri shell excluded locally w/o WebKitGTK)
cargo clippy --workspace -- -D warnings
cd frontend && npm install && npm run build && npm run typecheck
```

The Tauri shell (`desktop/tauri-app`) additionally needs WebKitGTK 4.1 dev libraries on Linux
(see `docs/architecture/compatibility-matrix.md`); CI builds it on all three OSes.

## Principles

Local-first privacy · binaries never auto-executed · every derived fact carries provenance +
confidence · AI claims cite evidence or say so · no fake UI. Licensed for authorised analysis
only (interoperability, security research, education, defence) — see `docs/legal/licence-report.md`.
