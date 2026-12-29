# RAVEL Requirements Catalogue (PHASE-00 · TASK-00.01.002)

Source of truth: `PLAN.md` §4, §6, §9, Appendices B–K. This file is the traceable catalogue;
`PLAN.md` Appendix K.3 maps each ID to phases and test evidence.

## Functional requirements

| ID | Requirement | Tier (PLAN §9) | Phase |
|---|---|---|---|
| REQ-G1 | Load/identify/safely parse ELF, PE, Mach-O, objects, archives, raw firmware; malformed input never crashes the app | Reliable | 02 |
| REQ-G2 | Disassemble x86-64/x86, AArch64/ARM (MVP); RISC-V/MIPS/PPC capability-gated, via normalised instruction model | Reliable | 03 |
| REQ-G3 | Recover functions (confidence-scored), CFG, call graph, xrefs, strings, imports/exports, symbols, dominators, loops | Reliable w/ confidence | 03–04 |
| REQ-G4 | Pseudocode via Ghidra/Rizin adapters (normalised, provenance-tagged) and incrementally-matured RAVEL-native decompiler; never claim parity without differential evidence | External → Research | 05, 13 |
| REQ-G5 | Versioned SQLite projects: runs, graph, annotations, types, AI findings, workspace layout; raw bytes referenced by hash | Reliable | 01, 04 |
| REQ-G6 | MCP server (STDIO default, opt-in loopback HTTP): typed tools/resources/prompts, permission tiers T0–T5, audit, cancellation, pagination | Reliable | 08 |
| REQ-G7 | Internal AI investigator over graph/IR/decompiler; every observed claim cites resolvable evidence; local-model support | Reliable (assisted) | 09 |
| REQ-G8 | Opt-in isolated dynamic analysis via GDB/LLDB/Frida/DAP adapters; consent + sandbox; capability matrix honest per OS/arch | External | 10 |
| REQ-G9 | Binary diff, signatures/library/compiler/packer identification, defensive indicators (labelled indicators, never verdicts) | Reliable→Research | 11 |
| REQ-G10 | Professional desktop UX (Tauri 2 + Lit): dockable workspace, virtualised viewers, synced assembly↔pseudocode↔graph, WCAG 2.2 AA target | Reliable | 06–07 |
| REQ-G11 | Plugin ecosystem: sandboxed WASM/WASI by default, trusted native only with explicit approval, public SDK | Reliable | 12 |
| REQ-G12 | Headless operation of the same core (CLI/MCP without UI) for CI and agent use | Reliable | 08 |

## Non-functional requirements

| ID | Requirement | Measured by |
|---|---|---|
| NFR-G1 | Handle ≥100 MiB binaries / ≥5·10⁴-function projects with responsive, virtualised UI; bounded memory (PLAN App. J.1 provisional budgets, ratified PHASE-01/13) | Benchmark harness (`benchmarks/`, PLAN §38) |
| NFR-G2 | Hostile-input safety: bounded parsing everywhere, fuzzing from PHASE-02, `LIMIT_EXCEEDED` instead of crashes/OOM | Fuzz campaigns, §37 |
| NFR-G3 | Local-first privacy: full static analysis offline; external AI egress explicit, previewed, audited | Disclosure UX tests (09) |
| NFR-G4 | Cross-platform: Linux (WebKitGTK), Windows (WebView2), macOS (WKWebView) — matrix in `docs/architecture/compatibility-matrix.md` | CI matrix (13) |
| NFR-G5 | Supply-chain hygiene: lockfiles committed, `cargo-deny` advisories+licences, npm audit, pinned toolchains | CI (01) |

## Personas (PLAN §6)

Security researcher/malware analyst · reverse engineer (interoperability/legacy) ·
firmware/embedded analyst · maintainer/incident responder · automation/MCP operator ·
plugin author. Core workflow: *Import → triage (no execution) → analyse → navigate synced
views → annotate → AI/MCP investigate with evidence → optionally debug in isolation → export.*

## Explicit non-goals

Guaranteed source-code reconstruction · guaranteed packer unpacking · bundled proprietary
engines (IDA/Binary Ninja) · auto-execution of samples (any path, any actor) ·
mobile/web clients · multi-user server in v1 (PLAN §47 research).

## Traceability (REQ/NFR → phase → primary evidence)

Full matrix per PLAN App. K.3; evidence artefacts are linked at each phase
exit in `docs/roadmap-status.md` (PLAN §44).

| ID | Phase(s) | Primary evidence |
|---|---|---|
| REQ-G1 formats | 02 (11) | Format golden suites + fuzz-smoke |
| REQ-G2 disassembly | 03 | Golden + differential decode vs reference |
| REQ-G3 functions/CFG/xref | 03–04 | expected.json corpus precision/recall (App. K.4) |
| REQ-G4 pseudocode | 05, 13 | Adapter fixtures; native-tier decision record |
| REQ-G5 persistence | 01 ✅ foundation, 04 | Migration up/down + corruption tests (`project-store`) |
| REQ-G6 MCP | 08 | §37 MCP protocol suite + OpenCode interop smoke |
| REQ-G7 AI | 09 | App. H.6 eval metrics (evidence validity, tier violations = 0) |
| REQ-G8 dynamic | 10 | Isolation checklist tests; capability matrix = tested matrix |
| REQ-G9 diff/intel | 11 | Diff/signature corpus reports |
| REQ-G10 UX | 06–07, 13 | §32.1 state-matrix walkthrough; perf/DOM budgets |
| REQ-G11 plugins | 12 | Sandbox escape suite; example plugins |
| NFR-G1 scale/perf | 13 (+01 baselines ✅) | App. J.1 budget runs (`benchmarks/results/`) |
| NFR-G2 hostile-input safety | 02→13 | Fuzz campaigns; LIMIT_EXCEEDED tests |
| NFR-G3 privacy | 01 ✅ seams, 09 | Redaction tests (`telemetry`); disclosure UX tests (09) |
| NFR-G4 cross-platform | 13–14 | CI matrix (shell compile ×3 OS from PHASE-01 ✅) |
| NFR-G5 supply chain | 01 ✅ | cargo-deny + npm audit in CI; lockfiles committed |

## PHASE-01 acceptance hooks (foundation evidence)

Workspace builds/tests warning-clean · migration up/down + newer-schema
refusal tests · IPC contract (DTO serde + frontend guards) · crate-boundary
check in CI · shell opens a real empty project end-to-end (Rust service +
persisted SQLite; frontend verified by typecheck/build, shell compile in CI).
