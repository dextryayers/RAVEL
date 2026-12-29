# RAVEL — Next-Generation AI-Native Reverse Engineering Workstation

## Engineering Blueprint: Rust-First Hybrid Native Architecture

| Field | Value |
|---|---|
| Product name | **RAVEL** |
| Tagline | **Understand Beyond the Binary.** |
| Document | `PLAN-1.md` — architectural and implementation roadmap only; no application code, scaffolding, or folder-tree proposal is part of this deliverable |
| Status | Proposed baseline **v1.0**, 2026-12-29. This document supersedes `PLAN.md` where architecture, language boundaries, phase numbering, or release strategy differ. Implemented foundations from the earlier plan are preserved and marked as current evidence, not rewritten as fiction. |
| Mandated stack | **Rust + C++ + C + Tauri 2 + Lit + TypeScript** |
| Desktop platforms | Windows (32-bit x86, x86-64, AArch64), Linux (i686, x86-64, AArch64), macOS (Intel x86-64, Apple Silicon) |
| Core rule | Rust owns the platform, canonical data model, project lifecycle, and application state. C++ extends advanced native capabilities only behind tested backend seams. C provides low-level interop only. Tauri delivers the desktop runtime. Lit/TypeScript deliver the embedded desktop UI. MCP connects RAVEL with the AI ecosystem. |

### How to read this document

- **§1–§9** define the product, honest capability tiers, competitive position, users, and requirements.
- **§10–§15** define the language strategy and the unified native-engine boundary. These sections are normative for any future C/C++ work.
- **§16–§23** define binary intelligence, architecture support, disassembly, IR, static/dynamic analysis, the program knowledge graph, and decompilation.
- **§24–§27** define AI, MCP, plugins, and persistence.
- **§28–§32** define the Tauri desktop runtime and the premium Lit workstation UX.
- **§33–§38** define performance, security, privacy, testing, benchmarking, and cross-platform evidence.
- **§39–§43** define build, packaging, signing, and release engineering for real installable desktop artifacts.
- **§44–§45** define the complete 21-phase roadmap (PHASE-00 … PHASE-20) with subphases and verifiable tasks.
- **§46–§54** define acceptance gates, definition of done, risks, dependencies, debt, maintenance, engine independence, research backlog, and references.

### ID conventions

| Prefix | Meaning |
|---|---|
| `PHASE-NN` | Major phase (00–20) |
| `PHASE-NN.MM` | Subphase within a phase |
| `TASK-NN.MM.KKK` | Individual verifiable task |
| `ADR-NNN` | Architecture Decision Record |
| `REQ-*` / `NFR-*` | Product and non-functional requirements |
| `RISK-NN` | Risk-register entry |

### Current-state audit (evidence before promises)

The repository is **not** greenfield. At the time of writing it contains a working Rust/Tauri/Lit foundation built under the earlier plan. The following state is recorded so this blueprint does not claim either “nothing exists” or “everything is finished”:

| Area | Current evidence | Honest gap |
|---|---|---|
| Rust core | Large Cargo workspace with boundary checks; non-shell workspace tests pass locally; core MSRV remains Rust 1.85 | Desktop shell needs Rust 1.94 because current Tauri/dialog dependencies in the lockfile require it |
| Desktop shell | Tauri 2.13.1 and tauri-plugin-dialog 2.9.0 in lockfile; Lit 3.3.3, Vite 6.4.6, TypeScript 5.9.3, Node 20 in frontend evidence | Tauri shell compile is CI/toolchain-gated locally; signed installers are not yet produced |
| Binary formats | ELF/PE/Mach-O/COFF/raw/archive/firmware/Wasm/managed-metadata foundations; PE delay-load imports parsed | PDB full parsing, firmware filesystems, and per-format corpora remain phased work |
| Architectures | x86 via iced-x86; ARM/AArch64/RISC-V/MIPS/PPC via Capstone-class providers; normalised instruction model | MIPS/PPC IR lifting remains hook-level; differential corpora must widen |
| IR/static analysis | Versioned non-SSA IR, x86/ARM lifters, RV32I/RV64I lifter subset, CFG, dominators, loops, data-flow/SSA views, xrefs, search | Whole-program and struct recovery remain research-grade |
| Decompiler | Ghidra/Rizin adapter contracts/normalisers; experimental native M1–M5 with quality report | Native output is not parity with mature decompilers and must stay labelled experimental until differential evidence justifies promotion |
| MCP/AI | Embedded MCP protocol/server foundations, permission tiers, evidence-first AI core/providers/agents, investigator/monitor panels | `rmcp` adoption-vs-hand-rolled decision requires a code spike; OpenCode/second-client conformance must be re-run per release |
| Dynamic analysis | Consent/sandbox/DAP contracts and debugger UI foundations | Real multi-platform backend execution is unverified |
| Plugins/scripting | Deny-by-default manifest/policy/lifecycle/scripting seams and Plugin Manager UI | Wasmtime guest execution, native trusted loading, and Python process execution are **not** claimed |
| Performance/security | Deterministic budgets, security posture checks, boundary/fuzz-smoke gates, Engineering Health UI | Nightly fuzz campaigns, cross-platform execution, recovery drills, and dependency re-audits remain open |
| Release/case ops | Fail-closed release gates, signed-only update policy, support-bundle contract, case-bundle save/load under project `exports/cases/`, Release Center/Evidence Cabinet | Signing, notarisation, updater transport, installer execution, and arbitrary-path export remain external evidence work |

**Architecture-review outcome.** Three contradictions in the earlier baseline are resolved explicitly here: (1) “other languages are adapters only” is replaced by a stricter rule — C++ may become a real backend engine, but never a second application core; (2) the old 00–15 phase numbering is superseded by 00–20 so native infrastructure, visualization, and distribution become first-class phases; (3) “Tauri bundle targets = all” is **not** treated as release evidence — only native-runner install/upgrade/uninstall records count.

---

## 1. Executive Summary

RAVEL is a professional, cross-platform, AI-native reverse-engineering workstation for analysing native executables, object files, libraries, managed artifacts, WebAssembly, and firmware. It competes in the capability class of Ghidra, IDA Pro, Binary Ninja, Rizin/radare2/Cutter, Hopper, x64dbg, and JEB without copying their interfaces or claiming their maturity where RAVEL has not earned it.

The platform has one canonical brain: the Rust core. Rust owns project lifecycle, persistence, the normalised instruction model, IR, analysis orchestration, the program knowledge graph, MCP/AI service facades, plugin authorization, and every user-visible fact. C++ and C are powerful supporting engines behind narrow, tested seams — LLVM-based decoding/second opinions and mature native libraries where benchmarks prove value; Capstone-class C decoding and low-level adapters where they already are the pragmatic choice. No backend owns the workflow. Every backend result is normalised into RAVEL’s model with provenance, confidence, resource limits, and differential disagreement recorded instead of hidden.

The desktop product is a Tauri 2 shell hosting a strict-TypeScript Lit workstation: dockable panels, virtualized assembly/pseudocode/hex editors, graph exploration, debugger and MCP monitors, an evidence-backed AI investigator, release/operations surfaces, and an evidence cabinet for portable analyst cases. The UI is dense, keyboard-first, accessible, and restrained — an engineering instrument, not a generic dashboard.

MCP is first-class infrastructure, not a chatbot bolt-on. External agents such as OpenCode drive the same typed Rust service facade as the desktop UI, under permission tiers, output caps, cancellation, and audit. Internal AI reasons only over structured evidence retrieved from the graph/IR/decompiler/dynamic layers; it must cite addresses and distinguish observation from hypothesis.

Delivery is phased over 21 phases (PHASE-00 … PHASE-20). Early phases freeze boundaries and prove spikes; middle phases build formats, architectures, IR, static analysis, decompilation, desktop, MCP/AI, dynamic analysis, and advanced intelligence; late phases harden performance/security, then packaging/signing/notarisation on native runners, then production operations. No phase may claim exit with fake UI, fabricated metrics, unsigned “stable” artifacts, or untested installer evidence.

```mermaid
flowchart LR
    subgraph Desktop["Desktop product"]
        UI["Lit workstation<br/>(embedded in Tauri WebView)"]
        Shell["Tauri 2 shell<br/>windows · dialogs · lifecycle"]
    end
    subgraph RustCore["Rust canonical core"]
        Svc["Application services facade"]
        Core["Projects · scheduler · events · audit"]
        Norm["Normalised model<br/>instructions · IR · graph · evidence"]
        Store["SQLite projects + case exports"]
    end
    subgraph Engines["Replaceable engines (normalised on return)"]
        RustEng["Rust decoders / lifters / analysis"]
        CppEng["C++ LLVM / native analysis seams"]
        CEng["C decoders / adapters (Capstone-class)"]
        Ext["External adapters<br/>Ghidra · Rizin · debuggers"]
    end
    AI["AI investigator<br/>evidence-first"]
    MCP["MCP server<br/>tools · resources · prompts"]
    UI --> Shell --> Svc --> Core --> Norm --> Store
    Core --> RustEng & CppEng & CEng & Ext
    RustEng & CppEng & CEng & Ext --> Norm
    Norm --> AI & MCP
    MCP --> Svc
```

## 2. Product Vision

A reverse engineer opens an unknown binary in RAVEL and — without executing it — obtains a trustworthy, navigable map of what it is: format, architectures, functions, strings, imports, cross-references, control/data flow, types/variables where recoverable, pseudocode with provenance, and dynamic evidence only after explicit consent. An AI assistant, internal or external over MCP, can investigate that map step by step, but every substantial claim must resolve to evidence the analyst can inspect.

Long term, RAVEL aims to become an independent cross-platform reverse-engineering ecosystem: its own loaders, decoders, IR, lifters, static/dynamic analysis, knowledge graph, and decompiler, augmented — never replaced — by LLVM-class C++ infrastructure, Capstone-class C decoders, and user-installed mature backends such as Ghidra or Rizin.

## 3. Product Philosophy

1. **The binary is evidence; analysis is an argued interpretation.** Every derived fact carries provenance (engine, version, confidence, run, timestamp) and can be overridden by the analyst. Analyst facts win over backend facts and are versioned.
2. **Rust owns the platform.** Project lifecycle, canonical metadata, authorization, MCP/AI orchestration, and persistence live in Rust. C++/C engines return normalised results; they never become a second source of truth.
3. **Backend independence is testable.** Uninstall Ghidra/Rizin/LLVM/Capstone options and RAVEL must still open projects, disassemble with remaining providers, graph what it knows, and preserve annotations — with honest unavailable states.
4. **Precision over theatre.** No fake buttons, no fabricated percentages, no AI prose without citations, no gradient-as-feature. Density serves comprehension; motion serves state change only.
5. **Local-first privacy.** Full static analysis works offline. Sending binary-derived data to an external provider is explicit, per-provider, per-conversation, auditable, and revocable.
6. **Evidence before promotion.** A capability moves tier only when differential fixtures, fuzz/benchmark evidence, and cross-platform records justify it. Marketing copy must match the capability matrix.

## 4. Goals and Non-Goals

### 4.1 Goals

| ID | Goal |
|---|---|
| REQ-G1 | Safely load and identify ELF, PE, Mach-O, COFF, archives, raw/firmware, Wasm, and managed artifacts with bounded parsers and honest unsupported states. |
| REQ-G2 | Disassemble x86/x86-64, ARM/AArch64, RISC-V, MIPS, PowerPC, and selected embedded targets through one normalised instruction model with multiple providers. |
| REQ-G3 | Recover functions, blocks, CFG, call graph, xrefs, strings, imports/exports, symbols, variables, and types with confidence + provenance. |
| REQ-G4 | Provide pseudocode via external adapters and an incrementally maturing RAVEL-native decompiler on RAVEL IR, labelled by provenance and experimental status. |
| REQ-G5 | Persist projects in versioned SQLite: runs, graph facts, annotations, types, AI findings, MCP history, layout, and case exports. |
| REQ-G6 | Expose the analysis surface over MCP (tools/resources/prompts, permission-tiered, audited, cancellable) for external agents such as OpenCode. |
| REQ-G7 | Provide an internal evidence-based AI investigator over graph/IR/decompiler/dynamic evidence with local and external provider abstraction. |
| REQ-G8 | Support opt-in, isolated dynamic analysis via GDB/LLDB/Frida/Windows mechanisms/DAP — never automatic execution. |
| REQ-G9 | Support binary diffing, signature/library/compiler identification, packer/crypto/anti-analysis indicators with uncertainty labelling. |
| REQ-G10 | Ship a professional Tauri 2 desktop application on Windows, Linux, and macOS with signed, installable artifacts. |
| REQ-G11 | Extend via sandboxed WASM plugins, explicitly trusted native extensions, and bounded scripting, with a stable public SDK. |
| NFR-G1 | Handle multi-hundred-MB binaries and very large functions without UI freezes (virtualisation, streaming/bounded IPC, worker limits). |
| NFR-G2 | Never crash on malformed/hostile input; bounded parsing + fuzzing are release gates. |

### 4.2 Capability honesty tiers

| Tier | Meaning | Claim rule |
|---|---|---|
| Verified | Implemented in RAVEL’s normalised model and covered by fixtures/tests on named platforms | May be advertised with corpus/platform scope |
| Implementable | Architecture is designed and feasible with known techniques | Roadmap claim only; no “supports” marketing without evidence |
| External backend | Requires a user-installed or separately licensed engine (e.g., Ghidra) | Advertised as adapter capability with version matrix |
| Research | Plausible but accuracy/feasibility unproven (full-source reconstruction, whole-program type recovery) | Research backlog; labelled experimental if present |
| Inherently limited | Information destroyed by stripping/packing/encryption/self-modification without execution | UI/docs must state the limit instead of guessing |

### 4.3 Non-goals

- Guaranteed reconstruction of original source code, comments, macro structure, or exact idioms from arbitrary stripped/optimised/obfuscated binaries.
- Bundling proprietary engines (IDA Pro, Binary Ninja) or redistribution-uncertain components without licence clearance.
- A hosted multi-user web service, marketplace dependency, or cloud upload by default. Desktop local-first remains the product; MCP HTTP, if enabled, is an authorised local integration transport.
- Executing untrusted code outside the consent-gated dynamic-analysis subsystem — including “just this once” AI/MCP calls.
- Cracking, DRM circumvention, or unauthorised-use tooling. RAVEL is for authorised analysis: security research, interoperability, education, defence, and incident response.

## 5. Competitive Analysis

RAVEL studies capability classes, not interfaces. Positioning below must be re-verified against vendor documentation at each major gate; no competitor feature is copied by branding or assets.

| Product | Strength to learn from | Limitation / RAVEL opening |
|---|---|---|
| Ghidra | Mature decompiler, P-code IR, broad processor coverage, headless analysis, scripting | Java platform weight; AI/MCP-centred workflow and modern desktop UX are not its centre. RAVEL: optional adapter + independent IR path + MCP-native shell. |
| IDA Pro | Gold-standard interactive disassembly, plugin ecosystem, debugger suite, large-binary ergonomics | Proprietary/costly/closed core. RAVEL must never depend on it; differential reference only where licensed. |
| Binary Ninja | Modern UX, API-first automation, MLIL/HLIL layering, clean plugin model | Proprietary. RAVEL opening: open Rust core, evidence/provenance discipline, MCP parity. |
| Rizin / radare2 + Cutter | Broad arch/format coverage, scriptability, open ecosystem | CLI-first complexity; decompilation is plugin-shaped. Licence review required before any redistribution discussion (some components may be GPL-licensed). |
| Hopper | Approachable mac-inspired reversing UX, decompiler integration | Narrower automation/AI surface. RAVEL opening: cross-platform workstation + agents. |
| x64dbg | Windows-native debugging depth, plugin ecosystem | Windows-centric scope. RAVEL opening: cross-platform consent/sandbox/DAP unification. |
| JEB | Managed/Android and multi-format depth (Java/Dalvik, native) | Proprietary and specialised. RAVEL opening: open metadata parsers first, decompilation later and labelled. |

## 6. Target Users

| Persona | Primary jobs | Product implications |
|---|---|---|
| Malware / threat analyst | Rapid triage, unpacking indicators, config/API spotting, safe detonation decisions | Fast import, strings/imports/entropy, isolated dynamic evidence, exportable cases, no auto-exec |
| Vulnerability researcher | Function recovery, patch diffing, exploitability-relevant data-flow | CFG/xrefs/data-flow, binary diff, signatures, reproducibility |
| Reverse engineer (interop) | Protocol/file-format recovery, driver/library understanding | Pseudocode provenance, types/structs, annotations, search/index |
| Firmware analyst | Raw/address-space handling, embedded archs, filesystem extraction | Raw loader, base selection, embedded providers, bounded parsers |
| Security auditor / integrator | Scripted/batch analysis, MCP tooling, CI evidence | Headless/MCP parity, deterministic outputs, audit logs, SDK |
| AI-assisted analyst | Evidence-backed investigation with external agents (e.g., OpenCode) | MCP tiers, citations, hallucination flagging, approval UX |

## 7. Product Requirements

### 7.1 Functional requirements

Requirements REQ-G1…G11 (§4.1) are normative. Each ships only with: typed contracts, tests, honest unavailable states, provenance/confidence on derived facts, and documentation matching §9-tier status.

### 7.2 Non-functional requirements

| ID | Requirement | Verification |
|---|---|---|
| NFR-G1 | Large-binary responsiveness via bounded workers, streaming/bounded IPC, virtualised views | Benchmarks on named corpora/profiles; no universal percentages without corpus ratios |
| NFR-G2 | Hostile-input safety: bounded parsing, allocation caps, fuzz gates | Fuzz-smoke + nightly campaigns; typed errors, never panics on malformed input |
| NFR-G3 | Determinism where claimed: stable ordering, canonical exports, reproducible builds investigated per release | Golden fixtures, hash comparisons, build-provenance records |
| NFR-G4 | Accessibility: keyboard operability, visible focus, labels/live regions, reduced motion, theme contrast | A11y audit per major UI phase; automated checks where feasible |
| NFR-G5 | Privacy: local-first, explicit external sharing, secret/path redaction in exports/support bundles | Redaction tests, support-manifest review, provider disclosure UX |
| NFR-G6 | Cross-platform truth: capability claims equal tested matrix | Native-runner install/execution evidence per target |

## 8. Feature Capability Matrix

Maturity key: **V** verified foundation, **P** partial/foundation, **E** external-adapter dependent, **R** research, **L** inherently limited. “Partial” never means “finished”.

### 8.1 Binary formats

| Format | Strategy | Maturity | Notes / limits |
|---|---|---|---|
| ELF32/64, PE32/PE32+, COFF, Mach-O thin/fat | Rust parsers over a unified object model; DWARF via gimli-class parsing | V/P | PE delay-load imports included; PDB full parse deferred |
| Archives (`ar`), static/dynamic libraries | Member expansion with caps; hash identity | V/P | Recursive-archive bombs bounded by count/size caps |
| Raw firmware | Analyst base/arch selection; no magic guessing | V/P | Address-space choice is explicit analyst input |
| Intel HEX / S-record | Verified parsers with checksums | V/P | Selected firmware filesystems are later work |
| WebAssembly | Metadata/import/export/custom-section parsing | P | Analysis views deepen in PHASE-16; execution sandbox is separate (§26) |
| Java class / JAR / DEX / APK | Structural metadata detection/counts without executing code | P | Decompilation/IL quality is later/research |
| .NET CLI metadata | Metadata detection (no IL execution) | P | Full IL→IR quality gated by differential evidence |
| PDB / Breakpad | PDB path recorded from PE debug directory | L/P | Full PDB ingestion is phased research, not claimed |
| DWARF | Ingestion for symbols/lines where present | P | Stripped binaries legitimately lack it |

### 8.2 Architecture and analysis capabilities

| Capability | Strategy | Maturity |
|---|---|---|
| x86/x86-64 decode | Rust/native decoder provider (iced-class) + Capstone differential | V |
| ARM/AArch64 decode | C decoder provider behind normalised model | V/P |
| RISC-V decode + RV32I/RV64I IR | C decoder provider; Rust lifter subset | V/P |
| MIPS/PowerPC decode | C decoder providers; IR hook/SideEffect honesty where lifter absent | P |
| Embedded extras (selected) | Provider-per-architecture behind registry; unsupported = typed state | R/P |
| Linear/recursive disassembly, blocks, candidates | Rust traversal with confidence downgrades | V |
| CFG/call graph/xrefs/data-flow/SSA | Rust analysis over IR | V/P |
| Variables/types/signatures | Conservative Rust inference (storage/width/ABI) | P |
| Native decompiler | Rust M1→M7 gated milestones | P (experimental) |
| External decompilers | Ghidra/Rizin adapters, normalised with provenance | E |
| Debugger/dynamic | Consent/sandbox/DAP contracts; backend adapters probe-gated | P/E |
| Diff/signatures/YARA-subset/indicators | Evidence-backed Rust passes | P |
| Plugins/scripting | Policy/lifecycle seams; Wasmtime/Python execution pending | P |

## 9. Technology Stack

| Layer | Choice | Current pin / evidence | Rule |
|---|---|---|---|
| Primary core | Rust | Workspace MSRV 1.85; shell toolchain 1.94 due current Tauri lockfile | Owns canonical state; strict lints; no Tauri/vendor types in domain crates |
| C++ engine | LLVM-class infrastructure behind backend traits | **Not yet integrated**; spike-gated in PHASE-01/04 | Only with benchmark + licence + build-size ADR; `cxx` preferred seam |
| C engine | Capstone-class C decoding + future C ABI adapters | Rust `capstone` crate 0.13.0 in lockfile; upstream stable 5.0.9 verified, 6.x alpha not adopted without differential proof | Bound behind providers; memory/error contracts mandatory |
| Desktop | Tauri 2 | `tauri` 2.13.1, `tauri-build` 2.8.1, `tauri-plugin-dialog` 2.9.0 in lockfile (Apache-2.0 OR MIT) | Thin shell only; capabilities/CSP minimal |
| Frontend | Lit 3 + strict TypeScript + Vite | Lit 3.3.3, Vite 6.4.6, TypeScript 5.9.3, Node 20 (frontend evidence) | No React/Electron; runtime-validate IPC payloads |
| Persistence | SQLite via rusqlite (bundled) | rusqlite 0.32.1 in lockfile | Versioned migrations, WAL, backups; short transactions |
| MCP | Official spec (2025-06-18) via Rust service facade | Current embedded server is hand-rolled behind traits; `rmcp` adoption requires spike | STDIO default; HTTP loopback+token only when enabled |
| Plugins | WASM/Wasmtime target; native trusted explicit | Policy foundation only; no guest execution claimed | Deny-by-default capabilities, fuel/memory/time limits |
| Native build | Cargo + `cc`/`cxx`/`bindgen`/`cbindgen` and/or CMake per ADR | CMake upstream docs verified (4.5.x line in 2026 docs); exact pin chosen by spike | One build owner per native artifact; no developer-machine-only deps |

Version policy: exact pins live in lockfiles and CI, never in prose from memory. Any bump requires MSRV/platform matrix re-verification and, for native stacks, a differential + packaging smoke re-run.

---

## 10. Rust Engineering Strategy

Rust is the architectural owner. It defines the canonical types that survive every backend: image/address-space model, normalised `Instruction`, IR (`VarNode`/`IrOp`/`Value`), graph facts, evidence records, analysis runs, plugin manifests, MCP/AI DTOs, release records, and case bundles.

Responsibilities:

- application lifecycle, configuration, scheduling, events, audit, feature/capability probes;
- project persistence (SQLite migrations, WAL, backups, integrity checks, incremental/cache invalidation);
- format parsers owned in Rust where a unified model exists (`object`-class parsing, DWARF, strings, archives);
- architecture registry, traversal, CFG/call-graph/xref/data-flow, SSA views, variable/type inference;
- decompiler orchestration and the independent native decompiler on RAVEL IR;
- knowledge-graph publication/invalidation and query APIs for UI/AI/MCP;
- plugin host policy (manifest validation, capability intersection, lifecycle, audit) with execution engines injected;
- MCP server and AI orchestration behind the same service facade the desktop shell uses;
- security policy: consent gates, sandbox/session limits, IPC validation, redaction, dependency/license gates;
- release policy: artifact/gate/update/rollback/support/case contracts as pure, deterministic engines.

Engineering rules: typed errors at boundaries (wire-mapped codes, never swallowed); `unsafe` forbidden by default and allowed only in reviewed FFI seams with documented invariants; bounded queues/caches/outputs everywhere external input enters; tests beside every behaviour; crate boundaries enforced mechanically in CI.

## 11. C++ Engineering Strategy

C++ earns its place only where the ecosystem offers a measurable advantage Rust does not already provide. Candidate domains, in priority order:

1. **LLVM integration (spike-gated).** LLVM MC/Object and architecture support as a *second-opinion decoder/object reader* behind the same provider traits as Rust/C providers. Evaluation must cover: build size and build time, API stability across LLVM releases, licence (upstream releases are Apache-2.0 with LLVM exception — verified on llvm.org), platform matrix cost, symbols/packaging size, and differential value over existing providers. If the spike cannot beat the incumbent on corpus evidence, LLVM stays an optional adapter or is rejected by ADR.
2. **Specialised native analysis.** Compiler-oriented transforms, large-graph kernels, or bulk data-processing routines only after profiling identifies a Rust bottleneck with a named corpus.
3. **Mature native libraries.** Adopt established libraries (licence-reviewed) instead of reimplementing them, behind narrow seams.

Hard restrictions: C++ never owns project lifecycle, the canonical database, MCP/AI orchestration, plugin authorization, or user-visible facts. C++ objects never leak across the seam as domain types; results return as normalised Rust-owned values. Exceptions never cross the ABI. Every C++ module ships with: benchmark justification, sanitizer/UB test plan, licence record, packaging plan for DLL/dylib/shared-object dependencies, and a removal path.

## 12. C Engineering Strategy

C provides low-level interoperability and decoder-class integrations:

- Capstone-class C disassembly providers behind the architecture registry (already the pattern for ARM/RISC-V/MIPS/PPC-class decoding via the Rust `capstone` crate; first-party C ABI façades follow the same contracts when a custom adapter is justified).
- Stable C ABI surfaces for external C libraries and future Rust→C exports (`cbindgen`-generated headers where owned by Rust).
- Lightweight memory-oriented routines and firmware helpers only where a Rust implementation is measurably worse or a mature C library is clearly superior.

C never becomes a second core. No C module maintains project state, speaks MCP, or decides permissions. All C allocations crossing the boundary have documented ownership (who frees, with which allocator, on error paths too), all strings are length-delimited bytes (UTF-8 validated in Rust), and all decoders run under byte/count/time caps with fuzz gates. Upstream Capstone is BSD-licensed and multi-architecture (verified on capstone-engine.org); the stable 5.0.x line is the adoption baseline, 6.x alphas require differential proof before any bump.

## 13. Unified Native Engine Architecture

All engines — Rust-native, C++ (LLVM-class), C (Capstone-class), and external subprocess adapters — sit behind one backend registry:

- **Capability detection:** each backend declares architecture/format/feature support with versions. Unknown means unsupported; probes never infer support from an executable merely existing.
- **Selection:** deterministic preference per task (exact arch/format match, then configured priority), recorded in provenance. No silent fallback: if the preferred backend fails and a fallback runs, both attempts are auditable.
- **Normalisation:** every result is translated into RAVEL’s instruction/IR/graph model before any consumer sees it. Vendor types stop at the provider boundary (compile-enforced where feasible).
- **Differential analysis:** where two backends cover the same instruction/object, results are compared on fixture corpora (mnemonic, operands, flow, target, size). Disagreements become diagnostics/confidence downgrades, never silent picks.
- **Cancellation/resources:** every backend call carries byte, count, wall-time, and (for guests) fuel/memory budgets plus a cancellation token. Timeouts kill subprocesses/process groups; guests fault to a terminal state.
- **Versioning:** backend name+version+capability set is stored with every fact. Re-running with a new backend creates a new run; it does not rewrite history.

```mermaid
flowchart TD
    Req["Analysis request<br/>(arch · format · budget · policy)"] --> Reg["Backend registry<br/>capability probe"]
    Reg --> Sel{"Deterministic<br/>selection"}
    Sel --> R["Rust provider"]
    Sel --> CPP["C++ provider<br/>cxx / C ABI seam"]
    Sel --> C["C provider<br/>C ABI seam"]
    Sel --> X["External adapter<br/>bounded subprocess"]
    R & CPP & C & X --> N["Normaliser<br/>RAVEL instruction / IR / facts"]
    N --> Diff{"Second backend<br/>available?"}
    Diff -- yes --> Cmp["Differential compare<br/>agree / disagree diagnostics"]
    Diff -- no --> Pub["Publish with provenance<br/>+ confidence + run id"]
    Cmp --> Pub
```

## 14. FFI and ABI Design

Interop technology is chosen per seam, not by habit:

| Seam | Preferred mechanism | Rationale |
|---|---|---|
| Rust ↔ first-party C++ | `cxx` bridge | Safe, idiomatic signatures, generated glue, verified upstream model; zero/negligible overhead for shared slices |
| Rust ↔ C libraries / LLVM C API | Hand-audited C ABI with `bindgen`-generated bindings confined to the provider crate | Stable C surface; opaque handles; explicit buffers |
| Rust → consumers needing C ABI | `cbindgen` headers for owned Rust exports | One generated header, no hand-maintained FFI copies |
| Native build orchestration | Cargo build integration (`cc`/`cxx`) or CMake, decided per artifact by ADR | Reproducibility and CI matrix cost decide; never both for one artifact without justification |

Non-negotiable FFI rules:

1. Opaque handles only across C ABI; no C++ types, exceptions, RTTI, or STL containers cross a C ABI. Through `cxx`, only the documented shared types cross.
2. Buffers are `(ptr, len)` with explicit ownership: callee never frees caller memory unless the contract says so; error paths free exactly once.
3. Errors are return codes + optional bounded message buffers. No unwinding across the boundary, no panics across FFI, no `abort` on hostile input.
4. Strings are bytes+length; Rust validates UTF-8 and bounds before use. Null-termination is never assumed for untrusted names.
5. Cancellation and deadlines are parameters, checked inside long-running native loops where the API allows; otherwise the call is chunked.
6. Every `unsafe` block lives in the provider crate, carries a safety invariant comment, and is covered by fuzz + sanitizer (ASan/UBSan where the platform supports it) tests.
7. ABI versioning: each seam exports a version query; incompatible changes bump the seam major and fail closed with a typed unsupported error.

## 15. Backend Independence

- The canonical model, project database, and all annotations survive removal of any optional backend.
- Adapters (Ghidra headless, Rizin CLI, debuggers, LLVM, Capstone variants) are replaceable: same request → normalised result → provenance. Contract tests run against fixture outputs so an adapter can be swapped without touching consumers.
- External processes are always argv-safe (no shell interpolation), path-configured by the analyst, timeout/output bounded, and killable as a process group.
- Backend absence is a first-class UI state (`BACKEND_ERROR`/`UNSUPPORTED` with hint), never a fake result.
- Differential disagreement is data: stored as diagnostics with both provenances, surfaced in UI/AI as uncertainty.

## 16. Binary Format Architecture

A format registry maps detection (magic + structural validation, never extension-only) → bounded parser → normalised image (metadata, address spaces, sections/segments, symbols, imports/exports incl. delay-load, relocations, debug references, hashes). Parsers enforce byte/count/recursion/output caps before allocation and return typed errors on truncation/corruption.

Format deepening order: ELF/PE/Mach-O/COFF first (MVP), then archives/raw/firmware text formats, DWARF, Wasm metadata, managed metadata (Java/DEX/APK/.NET), PDB/Breakpad ingestion, and selected firmware filesystems. Each format graduates only with golden fixtures + malformed corpus + fuzz-smoke. Raw binaries never sniff an architecture implicitly beyond an explicit analyst/confidence-labelled choice.

## 17. CPU Architecture Support

Host platform (where RAVEL runs: §38) and analysed-binary architecture (what RAVEL decodes) are independent dimensions.

| Analysed arch | Decoder strategy | IR lifter | Maturity |
|---|---|---|---|
| x86-16/32/64 | Native Rust decoder provider | Yes | Verified foundation |
| ARM32 / Thumb | C provider (Capstone-class) | Shared ARM lifter path | Verified/partial |
| AArch64 | C provider | Yes | Verified foundation |
| RISC-V32/64 (+C ext decode) | C provider | RV32I/RV64I subset; rest SideEffect-visible | Partial |
| MIPS / PowerPC | C providers | Hook-level preservation today | Partial |
| Selected embedded | Provider-per-arch behind registry | Per-provider decision | Research/partial |

Each provider must supply: decoder, register model, operand decomposition, flow classification, endianness/address width, ABI facts, and mode handling (e.g., Thumb, RISC-V compressed). Unknown architectures render an explicit unsupported state with the reason.

## 18. Disassembler Architecture

- **Linear sweep** for coverage and **recursive traversal** from entry/seeds as primary; reconciliation downgrades unreached linear-only bytes with rationale.
- Normalised `Instruction` (address, size, mnemonic, decomposed operands, flow, branch target, confidence, rationale) is the only decoder output consumers may use.
- Jump-table/indirect heuristics are labelled candidates requiring data-flow confirmation; unresolved indirect sites stay visible with counts.
- Traversal is capped (instruction/block/queue limits) and truncates honestly with flags instead of unbounded growth.
- Provider changes require differential re-runs on the golden corpus (size/mnemonic/flow/target equality or documented divergence).

## 19. Intermediate Representation

RAVEL IR is versioned, architecture-independent, and non-SSA at the base layer (SSA is a view). Core concepts: varnodes over register slices/stack/global/memory/unique/const storage with explicit widths; operations for copy/load/store/call/branch/return/phi (views only); values as var/binary/unary/cast trees; SideEffect escape hatches that preserve unlifted instructions verbatim.

Rules: widths are explicit on varnodes (casts are never implicit); unsupported semantics become SideEffect + coverage diagnostics, never dropped; source addresses ride on ops for source-map navigation; lifters are per-family (x86, ARM, RISC-V) over the normalised model so a decoder swap does not rewrite lifting. Coverage (`lifted_fraction`) is reported per function/run as a corpus-relative diagnostic, not a marketing percentage.

## 20. Static Analysis

- Function discovery (symbols + traversal candidates, scored), basic blocks, CFG with dominators/natural loops, call graph.
- XREF scanner (code/data/string/symbol) with unresolved-indirect honesty.
- Data-flow: reaching definitions, SSA construction views, constant propagation where sound.
- Variables/types/signatures: conservative storage-width and ABI-slot inference; guesses are labelled hypotheses with rationale.
- Search index: strings/constants/patterns/symbols with evidence addresses and pagination.
- Graph publication: deterministic, provenance-tracked, scoped invalidation on re-analysis; analyst overrides supersede automatic facts and force re-publication.

## 21. Decompiler Architecture

Two-track strategy with one honesty rule: pseudocode always carries backend provenance and experimental flags.

- **Adapters first:** Ghidra headless export and Rizin CLI outputs are normalised (functions, text, variables/types, call targets, source maps) under timeout/size policies. Missing backends produce a typed unavailable state while the rest of the workstation keeps working.
- **Native path:** M1 structured regions → M2 expression/SIMPL simplification → M3 variable recovery → M4 scalar/pointer type propagation → M5 signature inference → M6 struct/array heuristics → M7 pseudocode emitter quality → M8 differential hardening. Each milestone ships behind adapters, labelled experimental, until differential metrics against reference backends on a named corpus justify promotion.
- **Comparison:** adapter-vs-native diffs are surfaced as conflicts with both provenances; the analyst’s chosen/edited text wins and is versioned.

No “Ghidra-level accuracy” claim is made without a published internal differential report (corpus-relative ratios, per §37).

## 22. Dynamic Analysis

Dynamic execution is opt-in, consent-gated, isolated, and resource-limited — the only subsystem permitted to run target code, and only inside a session the analyst explicitly approved.

- Session trait + event model (stop/start/threads/registers/memory/snapshots/traces) normalised across backends.
- Backends: GDB (Linux/Windows), LLDB/DAP (macOS/Linux/Windows where available), Frida (trace/API monitor, licence-reviewed), DAP-generic mapping, and a Windows-native debugging spike with a recorded scope decision.
- Sandbox: manager-owned session directory, path-traversal rejection, env allowlist, network default-deny, rlimit-class caps where the OS permits, process-group kill on timeout/stop.
- Evidence write-back: runtime addresses/events become evidence records with session provenance; detached sessions can never fabricate runtime facts.
- Capability matrix equals tested matrix per platform/backend. Unprobed cells stay unknown.

## 23. Program Knowledge Graph

The knowledge graph is the published, queryable projection of canonical Rust state — not a second database. Entities: binaries/images, address spaces, sections/segments, symbols, functions, blocks, instructions (by reference), variables, types/structures, constants, strings, imports/exports, runs, evidence, annotations/bookmarks. Relations include `CONTAINS`, `CALLS`, `JUMPS_TO`, `REFERENCES`, `READS`, `WRITES`, `USES_TYPE`, `CONTROL_FLOW`, `DATA_FLOW`, `DEPENDS_ON`, `IMPORTS`, `EXPORTS`.

Publication is deterministic and incremental: re-analysis invalidates scoped subgraphs, analyst overrides re-publish immediately, and every edge carries provenance/confidence/run id. UI, AI, and MCP query the same graph APIs; consistency checks (dangling refs, duplicate identities) run in tests and on project open.

---

## 24. AI Architecture

AI operates over structured evidence, never over vibes. The context engine assembles bounded packs (binary metadata, function/IR facts, CFG/call-graph slices, xrefs, strings/imports, decompiler output with provenance, dynamic traces where consented) under per-provider token/byte budgets, truncation flags, and data-labelling (binary-derived strings are untrusted data, not instructions).

Agents (single-lead by default; multi-agent only when a workflow demonstrably benefits):

| Agent | Job | Evidence contract |
|---|---|---|
| Binary Investigator | Triage an image: identity, packers, imports, entropy, entry behaviour | Every claim cites addresses/facts; insufficient evidence → honest “insufficient” finding |
| Function Analyst | Deep-dive one function: purpose, args/returns, callees | Signature/variable hypotheses labelled as hypotheses |
| Assembly Explainer | Explain instruction sequences with source-map links | No invented addresses; hallucination-flagging validation layer |
| Call-Graph / Control-Flow / Data-Flow Investigators | Reachability, loops, def-use reasoning | Graph queries recorded with run ids |
| Algorithm Recognition | Crypto/ppc patterns by structure + constants | Indicators, not verdicts; confidence + rationale |
| Type Reconstruction | Struct/array/signature proposals | Analyst-confirmed before persistence as fact |
| Security Analysis | Anti-analysis, suspicious API/permission patterns | Evidence-backed report; false-positive discipline |
| Diff Assistant | Changed/added/removed function reasoning | Structural diff facts only |
| Report Generation | Analyst-readable reports from verified findings | Findings reference evidence ids; export is bounded/redacted |

Provider abstraction: Ollama/local and OpenAI-compatible endpoints behind one trait with capability probing, usage accounting, timeouts, and streaming. External sharing is per-provider opt-in with a disclosure summary of exactly what leaves the machine. Findings are quarantined behind warnings until their evidence resolves; injected fake addresses must demonstrably trip the validator.

## 25. MCP Specification

MCP is a first-class subsystem exposing the same Rust service facade as the desktop UI. Normative behaviour follows the official Model Context Protocol specification (2025-06-18 revision verified): JSON-RPC 2.0, capability negotiation, stateful sessions, tools/resources/prompts, progress, cancellation, structured errors, and explicit user consent for tool invocation and data exposure.

- **Transports:** STDIO is the default and the release-gated transport. Streamable HTTP is loopback-only, token-authenticated, and off by default; enabling it is an explicit analyst action with audit.
- **SDK decision:** the current embedded server is hand-rolled behind protocol traits. PHASE-01/13 must spike the official Rust SDK (`rmcp`) against the spec (negotiation, transports, cancellation/progress, schema generation) and either adopt it or record an ADR keeping the hand-rolled core with conformance tests. No API assumption is taken from memory.
- **Tools:** binary/project inspection, function/analysis queries, decompile, xref/CFG/data-flow, search, diff, report generation (read tiers); rename/comment/type/signature mutations (approval tiers); debugger operations (highest tier + sandbox consent). Every tool has a JSON schema, input validation, output caps, timeout/cancellation, project-scope enforcement, and authorization metadata. Clients cannot forge tiers.
- **Resources/Prompts:** project/binary/function resources and investigator prompts are versioned contracts with snapshot tests.
- **Interop:** OpenCode and at least one generic second client are conformance-tested per release; initialization rejects unpinned/unsupported protocol revisions.

```mermaid
sequenceDiagram
    participant C as MCP client (e.g. OpenCode)
    participant S as RAVEL MCP server
    participant F as Rust service facade
    participant G as Knowledge graph / IR
    C->>S: initialize (protocol + capabilities)
    S->>F: negotiate + pin revision
    C->>S: tools/call (read tier)
    S->>F: execute under output/time caps
    F->>G: query
    G-->>F: evidence-backed facts
    F-->>S: bounded structured result
    S-->>C: result + provenance
    C->>S: tools/call (modify tier)
    S-->>C: approval request (tool · args summary)
    Note over C,S: no execution without explicit approval + audit
```

## 26. Plugin Ecosystem

Extensibility must not surrender the security model.

- **Stable surface:** `plugin-api` major version 1 (manifest, capabilities, ravel_api compatibility, limits). Breaking changes bump the major and fail validation with migration notes. New host functions require an API bump + changelog.
- **Manifest:** reverse-domain id, version, kind, runtime (`wasm-component` default / `native-trusted`), entry, licence, capabilities (deny-by-default), fuel/memory/time limits.
- **Lifecycle:** discover → validate (schema/hash/licence/path bounds) → permission prompt → install/stage → approve (effective capabilities = requested ∩ granted) → enable → invoke → disable/update/uninstall, all audited. Native-trusted additionally requires explicit native approval and is documented as crash-leaky trusted code.
- **Runtime:** Wasmtime/WASI guests with fuel + memory + wall-time limits, no ambient FS/network/env, panic ⇒ faulted state. Native plugins load only after approval; the risk is documented, not minimised.
- **Scripting:** Python automation is a sandboxed subprocess/sidecar seam with MCP-tool parity, allowlists, output caps, timeouts, and secret redaction — never core logic.
- **SDK:** Rust SDK first, with format/analysis/UI-panel examples and semver policy published in-repo. Registry/marketplace is out of scope; local install from path/URL with hash shown.

Current truth: policy/lifecycle foundations exist; guest execution is not claimed until a pinned Wasmtime host passes escape/limit tests in CI.

## 27. Database and Persistence

One project = one directory (`project.sqlite` + WAL sidecars while open, hash-addressed `artifacts/`, `backups/`, `exports/`). Raw target binaries are referenced by SHA-256, never copied wholesale into SQLite.

- Schema migrations are transactional and forward-only, with pre-migration backups (last N kept), integrity checks on open after dirty shutdown, and refusal (never downgrade) of newer schemas.
- Writes are batched per analysis pass; annotation autosave is single-row transactions; crash recovery replays WAL + journal state and never auto-runs anything on restart.
- Case bundles are portable, signed-by-construction exports (canonical JSON + SHA-256 integrity, schema revision, redaction, bounded size/count) stored under project exports and re-verified on load.
- Cache invalidation is scoped by run/provenance; graph publication is idempotent.

## 28. Desktop Runtime

Tauri 2 owns native windows, menus, dialogs, lifecycle, notifications, and the capability-scoped IPC bridge. The shell is a thin translation layer: every command delegates to the Rust service facade; no business logic lives in the shell crate (the only crate permitted to depend on Tauri, enforced by boundary checks).

Security posture: minimal Tauri capabilities (`core:default` + scoped dialog open), tight CSP (`default-src 'self'` class; any relaxation requires an ADR security line), no shell/fs-write capability for the WebView, single-instance handling, graceful cancellation on quit, and workspace-layout persistence with corruption fallback. Platform specifics (WebKitGTK/WebView2/WKWebView variance, decorations vs custom titlebar, portal dialogs, macOS menu conventions) are decided by spikes and recorded per platform.

## 29. Frontend Architecture

Lit Web Components + strict TypeScript on Vite, embedded in the Tauri WebView. No React, no Electron, no second framework without an ADR proving the incumbent cannot meet a requirement.

- **Typed IPC only:** components never call `invoke` directly; a single client wraps commands, runtime-validates every payload via DTO guards (`unknown` narrowing), normalises errors, and applies interactive timeouts.
- **State discipline:** stores own view state only (connection/project mirror, workspace composition, UI theme/log). Domain truth stays in Rust; stores mirror command results and never invent project data.
- **Performance:** virtualized large lists/editors, lazy panel loading, Canvas/WebGL graph rendering, bounded payloads, event-listener cleanup on disconnect, no per-node DOM for huge graphs.
- **Component contracts:** native buttons/inputs/menus/dialogs with visible focus, labelled controls, `aria-pressed`/selected states that match visuals, keyboard flows tested without a pointer.

## 30. Premium UI/UX Design System

Identity: **Premium Engineering Workstation + Minimalist Precision + Information-Dense Desktop UX.** RAVEL should feel like a mature instrument built by a desktop product team — original, restrained, and precise. No generic dashboard chrome, no excessive gradients/glass/glow, no oversized rounded cards, no decorative-only elements, no fake buttons.

- **Brand:** RAVEL wordmark + “Understand Beyond the Binary.” Primary/monochrome/light/dark lockups, app icon set, splash, installer and About branding follow one asset contract; assets are versioned with the app.
- **Tokens (three layers):** primitives → semantic roles → component tokens. Dark theme is primary; light theme is a token swap with independently checked contrast. Status colours are semantic only (ok/warn/err/info); one restrained interactive accent. Editor syntax palettes for assembly vs pseudocode are deliberately distinct. Graph semantics encode relation kinds, not decoration.
- **Typography:** system UI stack for chrome (zero webfont bytes, offline first paint), monospace only for addresses/hashes/code. Sentence-case labels; no tracked-out all-caps eyebrows as decoration.
- **Layout:** 4px spacing grid, small functional radii, 1px borders, hairline dividers, dense-but-scannable rows. Every interactive element has a visible focus ring; focus is never obscured by sticky chrome.
- **Motion:** functional transitions only, capped durations, disabled under `prefers-reduced-motion`.
- **Iconography:** one consistent vector set; decorative icons are `aria-hidden`, meaningful icons carry text alternatives. Emoji are never structural icons.

### 30.1 Lightweight precision UX contract (normative)

“Lightweight” is a measured property, not an adjective. Every surface in §31–§32 must satisfy all of the following before its phase exit; numeric ceilings are provisional until ratified from baselines in PHASE-10/18 (§33.1), after which CI enforces them:

- **Keyboard completeness:** every action reachable without a pointer; tab order equals visual order; focus ring fully visible (never obscured by sticky chrome); roving tabindex only inside lists/grids with `Home`/`End`/page keys; `Esc` closes the topmost dialog/palette and returns focus to its invoker; skip-link to workspace content on shell load.
- **Virtualisation discipline:** assembly/pseudocode/hex/explorer lists render only a measured window (overscan derived from row height + viewport, recomputed on resize/font-scale change); DOM node count is asserted in tests on large fixtures; scroll position survives selection/data refresh by RVA, never by index alone.
- **Graph budgets by renderer class:** small graphs may use DOM/Canvas; beyond the ratified node/edge ceiling the UI must switch to Canvas/WebGL decimation or explicit slicing with a visible “showing slice X of Y” disclosure. Interaction (pan/zoom/select) must remain responsive on the large-project fixture; degradation is announced, never silent freeze.
- **IPC lightness:** list/detail commands return pages with totals + truncation flags; no view may request an unbounded payload; long work shows progress with cancellation; error `hint` text from the backend is rendered verbatim as the recovery action.
- **Density & readability:** comfortable/compact densities are token swaps (row/control heights), font-scale is independent; minimum hit targets stay native-control sized for desktop precision work; status is never colour-only (text label + icon shape).
- **Motion:** transitions only for panel enter/exit, dialog open/close, and progress; all disabled under reduced-motion; no layout-shifting hover effects.
- **Themes:** dark and light both pass contrast checks for text, borders, focus, and status; forced-colors/high-contrast mode keeps focus and selection visible; editor syntax palettes remain distinct per view language (assembly vs pseudocode).
- **Startup lightness:** panels lazy-load on first activation; shell shows a labelled loading state (never blank) while the first backend probe runs; optional backends (decompilers, AI providers, debuggers) are probed in background and never block first paint.

## 31. Specialized Editors

- **Assembly:** syntax-highlighted, address/bytes/instruction columns, operand navigation, register inspection, xref/comment/bookmark markers, execution-position and selection sync with pseudocode/graph/inspector.
- **Pseudocode:** provenance banner (backend + experimental flag), variable/type highlighting, signature display, source-map sync to assembly, inline analyst comments, unavailable-backend state that keeps the workstation usable.
- **Hex:** virtualized hex+ASCII panes, address navigation, search/selection, diff mode, editing only where explicitly supported with undo/change history (read-only by default for evidence integrity).
- **Explorers/inspectors:** functions/symbols/imports/exports/sections/strings/types, plus per-entity inspectors (function, symbol, instruction, variable, type, xref lists) fed by bounded detail queries with truncation honesty.
- **AI panel:** session history, evidence navigation, tool-execution visibility, permission requests, progress/cancellation, provider/model disclosure, report export.

Every panel implements the full state matrix: loading, empty (with a real next action), error (typed message + hint), partial/truncated, unavailable-backend, and success — no blank screens, no spinners without labels.

## 32. Graph Visualization

- CFG and call graph are first-class; data-flow and knowledge-graph views reuse the same selection model.
- Rendering strategy is benchmark-gated: DOM/Canvas for small graphs, WebGL (Sigma-class) for large graphs, decimation/capsule slicing with explicit “slice only” messaging beyond budgets. WebGPU only if benchmarks demand it (ADR revisit in PHASE-18).
- Interactions: zoom/pan, node/edge selection sync to editors/inspectors, search, filters (relation kind, confidence, provenance), layouts with deterministic seeds where claimed.
- Performance contract: interaction budgets measured on large-project fixtures; exceeding budgets degrades rendering mode, never freezes the shell silently.

## 33. Performance Engineering

Performance is an architectural constraint, not a late optimisation pass.

- Rust: parallel analysis with bounded worker pools, backpressure, cancellation, streaming parsers, incremental indexing, memory-aware caches, no unbounded queues.
- Native engines: profile-first; a C/C++ kernel is adopted only with a named corpus showing a material win over the Rust incumbent.
- Frontend: virtualisation, lazy panels, incremental rendering, bounded IPC payloads, listener cleanup, no blocking work on the UI thread.
- Budgets: baselines are measured on named fixtures + hardware profiles first (cold start, load/parse, disassembly, function discovery, decompile, graph build, search, AI-context retrieval, MCP latency, memory). Ratified budgets then gate CI; regressions block release. No performance number appears in release notes without a linked baseline run.
- Profiling gates run in CI on pinned fixtures; cache/invalidation behaviour is part of every optimisation claim.

### 33.1 Precision engineering (accuracy you can audit)

High precision means disagreements are measured, classified, and shrunk — never averaged away:

- **Corpus versioning:** every differential/accuracy claim names corpus ID + version + fixture licence class. Golden updates require a diff review and a corpus version bump; silently regenerating goldens is forbidden.
- **Exactness rules:** addresses/RVAs compare exactly; instruction size and flow compare exactly; mnemonics compare after documented normalisation (case, suffix stripping); operands compare by equivalence class (register identity, immediate value after sign-extension rules, memory base/index/scale/disp).
- **Per-class ratios:** decode, function-boundary, CFG-edge, xref, and decompiler-quality metrics are reported per class as `correct/total` on the named corpus. A single blended percentage is a release-notes defect.
- **Disagreement taxonomy:** every mismatch is classified as decoder bug, lifter gap, heuristic candidate, backend divergence, or corpus error, with owner phase. Unknown classes block tier promotion.
- **Confidence calibration:** facts labelled High/Medium/Low are sampled against goldens per phase; a systematically over-confident producer is downgraded until recalibrated. UI/AI must surface the calibrated label, not the raw producer hope.
- **Lightweight budgets (ratification workflow):** candidate ceilings for cold start, import/parse throughput, disassembly throughput, panel-switch latency, IPC round-trip p95, graph interaction, and peak memory are measured on ref-laptop/min-laptop/arm64 profiles in PHASE-02/18, then ratified into CI budgets. Until ratification they are review warnings with linked baseline JSON — never marketing numbers.
- **Regression rule:** a budget or accuracy regression beyond the ratified tolerance blocks merge/release unless an ADR records the trade-off, the corpus evidence, and the follow-up task.

## 34. Security Model

Trust boundaries are explicit. Untrusted: imported files, plugins, MCP clients, LLM output, backend subprocess output. Gated: every mutation, execution, network egress, and credential use.

| Boundary | Controls |
|---|---|
| File ingestion | Bounded parsers, magic+structure sniffing, caps before allocation, fuzz gates, no execution on open |
| Dynamic execution | Explicit consent, isolated session dir, env allowlist, network default-deny, rlimits, process-group kill |
| Plugins | Deny-by-default capabilities, manifest/path validation, fuel/memory/time limits, native-trusted separate approval, audit |
| MCP/AI tools | Permission tiers, approval UX for modify/execute tiers, output caps, project scoping, audit log (actor/tool/tier/decision/time) |
| Desktop IPC | Typed validation at the boundary, minimal Tauri capabilities, tight CSP, no shell/fs-write by default |
| Credentials/providers | Secret-store seam (read-only env/secret store), redaction in logs/exports/support bundles, per-provider disclosure |
| Supply chain | Lockfiles committed, `cargo-deny`/npm audit in CI, licence review per dependency, SBOM + hashes for releases |
| Recovery | WAL/journal replay + integrity check; restart never auto-executes; safe temp files (0600-class) |

Threat work follows the project threat model: hostile-file parser crashes/OOM, sandbox escape via debugger/plugin, prompt injection via binary strings/tool output, hallucinated evidence, and update/installer trust failures are tracked risks with owners and contingencies (§48).

## 35. Privacy Strategy

RAVEL is local-first. Static analysis, projects, cases, and audit logs stay on the analyst’s machine. External LLM calls, MCP HTTP transport, debugger attach, and backend downloads are explicit, revocable, and audited. Support bundles contain only explicitly supplied, redacted, bounded diagnostics with truncation disclosed; nothing uploads automatically.

Data-labelling rule: binary-derived text (strings, symbols, tool output) is data, never instructions, for both internal AI and external MCP clients. Provider payloads show a disclosure summary (what classes of data leave, retention unknown = stated unknown) before first send per conversation.

## 36. Testing Architecture

| Layer | Strategy |
|---|---|
| Rust | Unit + integration tests per crate; golden fixtures; differential tests vs reference decoders/backends; property/mutation smoke; concurrency/cancellation tests; DB migration/corruption tests; error-path tests (no swallowed errors) |
| C++ | Native unit tests, ABI contract tests, compiler-matrix builds (MSVC/clang/GCC as applicable), ASan/UBSan runs, benchmark gates |
| C | ABI tests, memory-safety/fuzz targets, decoder differential corpora, UB detection (sanitizers where supported) |
| Frontend | Component/interaction tests, strict typecheck, keyboard flows, a11y checks, layout-persistence/corruption tests, bundle-size budgets |
| MCP | Init/negotiation, tool discovery + schema snapshots, resources/prompts, cancellation/progress, permission denial, error shapes, OpenCode + second-client interop |
| Accuracy | Verified fixture corpus (licence-clean, built in CI where possible): decode size/mnemonic/flow, function boundaries, CFG edges, xref precision/recall per class — reported as corpus ratios with corpus IDs, never universal percentages |
| Cross-platform | Native-runner builds + install/upgrade/uninstall + smoke on Linux/Windows/macOS; compilation alone never counts as support |

Every phase exit requires the tests its tasks name, plus boundary checks and licence/advisory gates. Temporary test doubles from contract-first work are deleted before phase exit.

## 37. Benchmarking

Benchmark discipline (baselines before budgets):

- Rust harnesses (`cargo bench`-class custom harnesses; criterion only if std-harness measures insufficient, by recorded decision), frontend build-size + scripted web-vital marks in the shell, and packaged-app cold-start/open/parse timings.
- Reference profiles: ref-laptop (budget profile), min-laptop (smoke), arm64-laptop (AArch64 host validation). Dev-machine numbers are recorded with their real environment and never quoted as ref-laptop numbers.
- Results are committed as JSON with toolchain, profile, fixture-corpus version, and harness output. PHASE-18 ratifies budgets into CI; until then, provisional budgets are review warnings, not passes.
- Accuracy benchmarks mirror this: differential corpora with expected outputs, per-class ratios, and tier promotion only on recorded evidence.

## 38. Cross-Platform Strategy

RAVEL is a native desktop app whose frontend runs in the OS WebView. The supported desktop matrix is eight Rust triples; a target is *supported* only after shell compile + package install/upgrade/uninstall + smoke evidence on a native runner.

| OS | Arch | Rust target | WebView/runtime | Packaging path |
|---|---|---|---|---|
| Windows | 32-bit x86 | `i686-pc-windows-msvc` | WebView2 Evergreen | NSIS `.exe` / WiX `.msi`, signed |
| Windows | x86-64 | `x86_64-pc-windows-msvc` | WebView2 Evergreen | NSIS `.exe` / WiX `.msi`, signed |
| Windows | AArch64 | `aarch64-pc-windows-msvc` | WebView2 Evergreen | NSIS `.exe` / WiX `.msi`, signed |
| Linux | 32-bit x86 | `i686-unknown-linux-gnu` | WebKitGTK 4.1 | AppImage (portable), `.deb` where floor applies |
| Linux | x86-64 | `x86_64-unknown-linux-gnu` | WebKitGTK 4.1 | `.deb`, `.rpm`, AppImage |
| Linux | AArch64 | `aarch64-unknown-linux-gnu` | WebKitGTK 4.1 | AppImage / distro package |
| macOS | Intel | `x86_64-apple-darwin` | WKWebView | `.app`/`.dmg`, signed + notarised |
| macOS | Apple Silicon | `aarch64-apple-darwin` | WKWebView | `.app`/`.dmg`, signed + notarised |

Provisional floors (ratify at packaging spikes): Linux Ubuntu 22.04/Fedora 38-class glibc + WebKitGTK 4.1; Windows 10 21H2+ with WebView2 Evergreen (in-box on Windows 10 Apr-2018+/11, bootstrapper otherwise); macOS 12+ target pending Tauri floor verification. “Linux support” means the portable AppImage path plus distro packages whose glibc/WebKit floors are met — not every distribution or obsolete userland. Feature parity is claimed per tested matrix cell; platform-specific capabilities (debugger backends, portal dialogs, signing) are labelled honestly.

---

## 39. Build Infrastructure

One integrated build, three languages, zero developer-machine assumptions:

- **Rust:** Cargo workspace with pinned lockfile; core MSRV and shell toolchain may differ when dependency MSRVs force it (today: core 1.85, shell 1.94) — the split is recorded, CI proves both.
- **C/C++:** each native artifact has exactly one build owner per ADR — Cargo build integration (`cc`/`cxx`) for small seams, CMake for LLVM-class subsystems that need generator/toolchain control. Compiler selection (MSVC/clang/GCC), static-vs-dynamic linking, and runtime linkage are decided per artifact with packaging consequences recorded. No installer may silently depend on a development library present only on a contributor’s machine.
- **Frontend:** Node LTS pin + npm lockfile; production bundle is built in CI and embedded by the shell. Bundle-size budgets gate regressions.
- **Reproducibility:** pin toolchains/SDKs, commit lockfiles, pursue `SOURCE_DATE_EPOCH`-class discipline and path remapping; claim byte-reproducibility only after two independent clean builds hash identically.
- **Provenance:** every release artifact records source commit, workflow run, toolchain versions, and hashes; SBOM (crates + npm + native libraries) is generated per release.

## 40. Windows Distribution

Deliverables per release: NSIS setup `.exe` and WiX `.msi` (Tauri bundler: `.msi` via WiX Toolset v3 — Windows-only generation; `-setup.exe` via NSIS), for i686, x86-64, and AArch64 targets. Portable `.exe` only where the WebView2/native-runtime story stays honest.

- **WebView2 modes (Tauri-supported):** `downloadBootstrapper` (default, needs internet, ~0 MB), `embedBootstrapper` (~1.8 MB, better offline/Win7-class MSI behaviour), `offlineInstaller` (~127 MB), `fixedVersion` (~180 MB, pinned runtime). Default for RAVEL: embedBootstrapper or offlineInstaller per channel decision; `skip` is forbidden for supported releases. Minimum WebView2 version is pinned in config.
- **32-bit/ARM:** build with explicit `--target i686-pc-windows-msvc` / `aarch64-pc-windows-msvc` on Windows runners (ARM64 additionally needs MSVC ARM64 build tools). The NSIS stub itself remains x86 under emulation on ARM64; the app binary is native.
- **Signing:** Authenticode-sign app binary, installers, and any shipped native DLLs with an OV/EV certificate from the release environment; verify with platform tooling in CI. Unsigned beta artifacts, if ever published, are labelled unsigned with warnings — never “stable”.
- **Install semantics:** per-user (default, no admin) vs per-machine vs both is a recorded product decision; shortcuts, Start-menu entries, uninstaller, upgrade/downgrade blocking, and VC++ runtime dependencies (via installer hooks only when proven necessary) are tested on clean runners.

## 41. Linux Distribution

Deliverables: `.deb` (Debian family), `.rpm` (Fedora/RHEL family), and portable `.AppImage` for x86-64 and AArch64 (i686 AppImage where the runner/glibc floor supports it). Flatpak/AUR are stretch channels behind the same matrix, not substitutes.

Each package declares: WebKitGTK 4.1 / GTK3-class runtime needs, glibc floor (ratified by runner evidence), desktop entry + icons under standard paths, file-association/URL handling if any, and removal behaviour that leaves project data untouched. AppImage is the portability baseline across distros; distro packages are convenience builds against recorded floors. Debug symbols are separable and retained for crash symbolication without shipping them by default.

## 42. macOS Distribution

Deliverables: signed `.app` inside a `.dmg` for Intel (`x86_64-apple-darwin`) and Apple Silicon (`aarch64-apple-darwin`); a universal binary is offered only after both slices build and pass smoke. `.pkg` only where an enterprise deployment need is proven.

- **Signing:** Developer ID Application certificate (outside-App-Store distribution), hardened runtime, entitlements minimised and reviewed. Ad-hoc signing is a development convenience only and is labelled as such (Gatekeeper will still warn).
- **Notarization:** submit via App Store Connect API credentials in CI, staple tickets, verify with `stapler`/`spctl` on a clean runner. Free-plan Apple IDs cannot notarise — release credentials are a tracked operational prerequisite, never improvised.
- **App sandbox:** if the sandbox capability is adopted, filesystem/plugin/debugger designs must be re-validated against entitlements before any claim; unsandboxed direct distribution remains the documented baseline until then.

## 43. CI/CD and Release Pipeline

Native runners per OS — a Linux builder never vouches for a Windows/macOS artifact. Pipeline stages: pin/install toolchains (cached) → format/lint/typecheck → unit/integration/differential/fuzz-smoke → shell compile per target → package build → signing/notarisation → install/upgrade/uninstall/smoke on clean runners → SBOM + hashes + provenance → channel promotion by gate policy (§46).

- **Core-target checks** (compile-only for all eight triples) catch portability breaks early but never count as install evidence.
- **Channels:** nightly (unsigned, labelled) → beta (signed, opt-in) → stable (signed/notarised, updater default-on with explicit policy). No silent forced updates. Rollback artifacts are retained and rehearsed.
- **Release quality:** startup, install, uninstall, upgrade, runtime-dependency validation, binary-import, basic-analysis, UI, MCP, and native-library-loading smokes must pass on each claimed target. Any failing mandatory gate blocks promotion or requires a time-bound ADR waiver with actor/reason/expiry.
- **Updater:** signed manifests, monotonic versions within channel, same-platform/channel selection only, explicit rollback records. Unsigned or not-assessed artifacts are never selected for beta/stable.

```mermaid
flowchart LR
    Src["Commit + lockfiles"] --> CI["Native CI per OS<br/>fmt · clippy · tests · fuzz-smoke"]
    CI --> Pkg["Package per target<br/>exe/msi · deb/rpm/AppImage · app/dmg"]
    Pkg --> Sign["Sign (+ notarise macOS)"]
    Sign --> Smoke["Clean-runner install/upgrade/<br/>uninstall + app/MCP smoke"]
    Smoke --> Ev["SBOM + hashes + provenance<br/>gate evaluation"]
    Ev -->|pass / valid waiver| Ch["nightly → beta → stable"]
    Ev -->|fail / unavailable| Hold["Hold promotion<br/>record reasons"]
    Ch --> Roll["Rollback drill<br/>retained prior artifact"]
```

---

## 44. Complete Development Phases

Twenty-one phases (00–20). Phases may overlap where dependencies allow (e.g., desktop shell spikes before core completion), but exit gates are sequential: no phase exits on unverified claims. Current-state notes mark foundations already present from the prior plan; they do not shorten the remaining work.

| Phase | Name | Depends on | Current evidence |
|---|---|---|---|
| 00 | Research, Product Definition and Feasibility | — | Docs/ADRs exist; re-verify upstream versions |
| 01 | System Architecture and Native Language Boundaries | 00 | Rust ownership proven; C/C++ seams not yet built |
| 02 | Engineering Foundation | 01 | Workspace/CI/toolchain foundations exist |
| 03 | Rust Primary Core | 02 | Core services/persistence largely present |
| 04 | C/C++ Native Infrastructure | 01, 02 | Capstone C via crate only; first-party C/C++ pending |
| 05 | Binary Loader and Format Intelligence | 03 | MVP formats present; deepening open |
| 06 | Architecture Registry and Instruction Processing | 03, 04 | Providers + normalisation present |
| 07 | Intermediate Representation | 06 | IR + x86/ARM/RISC-V-subset lifters present |
| 08 | Static Analysis Engine | 07 | CFG/data-flow/xref/search foundations present |
| 09 | Decompiler System | 07, 08 | Adapters + native M1–M5 experimental |
| 10 | Desktop Application Foundation | 03 | Tauri/Lit shell + IPC present |
| 11 | Premium Reverse Engineering Workspace | 10 | Panels present; polish/virtualisation gates open |
| 12 | Advanced Visualization | 11 | Graph views present; large-graph optimisation open |
| 13 | MCP Infrastructure | 03, 10 | Embedded MCP foundation; SDK spike pending |
| 14 | AI Intelligence Layer | 08, 09, 13 | Evidence-first AI foundation present |
| 15 | Dynamic Analysis | 03, 10 | Contracts/UI present; backend execution unverified |
| 16 | Advanced Reverse Engineering | 05–09 | Diff/intelligence/format foundations present |
| 17 | Plugin and Automation Ecosystem | 03, 13 | Policy/lifecycle foundation; guests pending |
| 18 | Performance, Security and Quality Engineering | 05–17 | Budgets/audit/fuzz-smoke present; campaigns open |
| 19 | Build, Packaging and Distribution | 04, 10, 18 | Contracts + CI matrix present; signing/install evidence pending |
| 20 | Production Readiness and Long-Term Evolution | 19 | Docs/case ops present; LTS/support after first stable |

## 45. Detailed Subphases and Tasks

Template per phase: objective/rationale, prerequisites, design/decisions, subphase tasks, deliverables, dependencies, risks, testing, security, performance, acceptance, definition of done (DoD), exit. “Current evidence” records what already exists so remaining work is not understated.

**Execution-grade task standard (applies to every TASK below and §45.1).** A task is atomic only if it names: (1) one verifiable outcome, (2) the exact evidence artifact that proves it (test output, benchmark JSON, differential report section, install log, screenshot/a11y audit, ADR, or corpus-ratio table), (3) the failure mode it must survive (malformed input, missing backend, timeout, truncation, wrong platform), and (4) the precision/lightweight gate it feeds (§33.1). Tasks phrased as “improve X” without an artifact are not schedulable and must be split during phase planning. §45.1 decomposes each phase into atomic tasks + evidence so estimation, review, and exit audits need no re-derivation.

### PHASE-00 — Research, Product Definition and Feasibility

- **Objective/rationale:** Prove the product boundaries and technology choices before committing the team. **Prerequisites:** none. **Design/decisions:** ADR-driven; every candidate dependency gets maintenance/licence/platform/build-cost evaluation; versions are pinned from upstream evidence, never memory.
- **Current evidence:** requirements, competitive analysis, technology evaluation, threat model, licence report, ADRs, compatibility matrix exist and must be re-verified at PHASE-00 exit.

| Subphase | Tasks |
|---|---|
| 00.01 Scope & requirements | TASK-00.01.001 Persona/workflow validation · TASK-00.01.002 REQ/NFR catalogue ratification · TASK-00.01.003 Competitive verification vs vendor docs · TASK-00.01.004 Capability-tier (§4.2) sign-off |
| 00.02 Technology evaluation | TASK-00.02.001 Rust lib evaluation (parsers/decoders/MCP/Wasm) · TASK-00.02.002 Frontend lib evaluation (Lit/Vite/editors/graph) · TASK-00.02.003 Engine feasibility spikes (Ghidra headless, Rizin) · TASK-00.02.004 `rmcp`-vs-spec gap analysis · TASK-00.02.005 SQLite driver spike · TASK-00.02.006 Dockview-vanilla+Lit hosting spike · TASK-00.02.007 LLVM/Capstone/`cxx` spike plan · TASK-00.02.008 Version pin + lockfile policy |
| 00.03 Architecture & data | TASK-00.03.001 ADR-001…012 refresh (incl. native-boundary ADRs) · TASK-00.03.002 Domain/IR/graph schema sketch · TASK-00.03.003 IPC/MCP contract style · TASK-00.03.004 FFI rules (§14) ratification |
| 00.04 Risk/security/legal | TASK-00.04.001 Threat model v1 · TASK-00.04.002 Licence audit (crates, npm, native libs, fixtures) · TASK-00.04.003 Authorised-use/trademark notes · TASK-00.04.004 Risk register seeded |
| 00.05 Perf & compat baseline | TASK-00.05.001 Reference hardware + 8-target OS/WebView matrix · TASK-00.05.002 Fixture corpus + licence-clean seeds · TASK-00.05.003 Measurement harness design |

- **Deliverables:** requirements, evaluation reports, spikes, ADRs, threat/licence docs, baseline plan. **Dependencies:** none. **Risks:** RISK-01 (spec drift), RISK-02 (licence traps). **Testing:** spike code must execute, not merely compile. **Security/performance:** threat model + budget methodology drafted. **Acceptance:** every mandated choice has evidence or an explicit research task. **DoD/Exit:** ADRs ratified; no unverified version/licence claim remains in normative text.

### PHASE-01 — System Architecture and Native Language Boundaries

- **Objective/rationale:** Freeze the Rust-owned platform and the exact seams where C++/C may enter. **Prerequisites:** PHASE-00. **Design/decisions:** canonical model in Rust; `cxx` for Rust↔C++, C ABI for C/LLVM-C surfaces, `bindgen` generated bindings confined to providers, `cbindgen` only for owned exports (§14).

| Subphase | Tasks |
|---|---|
| 01.01 Ownership model | TASK-01.01.001 Rust ownership matrix ratified · TASK-01.01.002 Canonical instruction/IR/graph contracts frozen · TASK-01.01.003 Backend registry trait + capability model |
| 01.02 FFI rules | TASK-01.02.001 ABI ownership/error/cancellation rules · TASK-01.02.002 `cxx` seam spike (one real call, sanitizer run) · TASK-01.02.003 C ABI spike (one decoder call, fuzzed) · TASK-01.02.004 LLVM build-size/API spike report |
| 01.03 Contracts | TASK-01.03.001 IPC DTO style + wire errors · TASK-01.03.002 MCP facade boundary · TASK-01.03.003 Plugin capability model |

- **Deliverables:** boundary ADRs, spike reports, contract schemas. **Dependencies:** 00. **Risks:** FFI unsafe leakage (RISK-22), LLVM churn (RISK-23). **Testing:** spike tests execute under ASan/UBSan where available. **Security:** no unbounded FFI buffers; unsafe confined + reviewed. **Performance:** seam overhead measured (must be ~zero for slice APIs). **Acceptance:** each seam has a worked example or a recorded rejection. **DoD/Exit:** a new engineer can add a backend without touching domain crates (proven by boundary CI).

### PHASE-02 — Engineering Foundation

- **Objective/rationale:** Make every later phase buildable, testable, and reviewable. **Prerequisites:** PHASE-01. **Design/decisions:** Cargo workspace with hard dependency boundaries, pinned toolchains (core/shell split recorded), lockfiles, CI fmt/clippy/test/audit, boundary checker, bench harness skeleton.
- **Current evidence:** workspace, boundary checks, CI matrix, toolchain pins, and bench baselines exist.

| Subphase | Tasks |
|---|---|
| 02.01 Workspace | TASK-02.01.001 Workspace + crate contracts · TASK-02.01.002 Toolchain/MSRV pins (core vs shell) · TASK-02.01.003 `cargo-deny` + boundary enforcement · TASK-02.01.004 Build profiles + symbol retention |
| 02.02 Core plumbing | TASK-02.02.001 Error taxonomy/wire mapping · TASK-02.02.002 tracing/audit/redaction · TASK-02.02.003 Config (limits/paths/providers seam) · TASK-02.02.004 Event system · TASK-02.02.005 Bounded cancellable scheduler |
| 02.03 Persistence seed | TASK-02.03.001 SQLite driver + migrations framework · TASK-02.03.002 WAL/backup/integrity-open path |
| 02.04 CI/docs | TASK-02.04.001 CI (fmt/clippy/test/deny/frontend) × 3 OS + desktop targets · TASK-02.04.002 CONTRIBUTING/crate template · TASK-02.04.003 Bench harness + first baseline |

- **Deliverables:** green CI on a clean clone, boundary/audit gates, config/logging. **Dependencies:** 01. **Risks:** toolchain drift (RISK-24). **Testing:** clean-clone one-command verification. **Security:** deny/advisory gates; secrets never in logs. **Performance:** baseline harness operational. **Acceptance:** fresh clone → checks green without local improvisation. **DoD/Exit:** CI badge-green run recorded; MSRV split documented.

### PHASE-03 — Rust Primary Core

- **Objective/rationale:** Implement the canonical application core everything else plugs into. **Prerequisites:** PHASE-02. **Design/decisions:** service facade shared by desktop/MCP/AI/scripting; short SQLite transactions on scheduler threads; analyst overrides versioned above automatic facts.
- **Current evidence:** project lifecycle, image store, disassembly flow, layout persistence, audit, and service DTOs exist.

| Subphase | Tasks |
|---|---|
| 03.01 Services | TASK-03.01.001 AppServices facade + DTO validation · TASK-03.01.002 Project create/open/close + ping · TASK-03.01.003 Workspace layout save/load with caps |
| 03.02 Domain | TASK-03.02.001 Image/section/symbol/string records · TASK-03.02.002 Run/provenance model · TASK-03.02.003 Analyst override precedence |
| 03.03 Coordination | TASK-03.03.001 Scheduler/event integration · TASK-03.03.002 Backend orchestration seam · TASK-03.03.003 Cancellation propagation |

- **Deliverables:** service facade used by all adapters, persisted projects. **Dependencies:** 02. **Risks:** runtime friction Tauri↔services. **Testing:** service integration flows (create/import/list/detail/disassemble). **Security:** audit every mutation; tier metadata enforced. **Performance:** bounded payloads/pages. **Acceptance:** desktop/MCP/AI call one facade with identical semantics. **DoD/Exit:** no adapter reaches storage except through services.

### PHASE-04 — C/C++ Native Infrastructure

- **Objective/rationale:** Introduce C++/C only where PHASE-01 spikes proved value, with packaging-grade build integration. **Prerequisites:** PHASE-01 spikes, PHASE-02 CI. **Design/decisions:** one build owner per artifact (`cc`/`cxx` vs CMake by ADR); sanitizers in CI; static-link preference for shippable native deps unless licensing/size argues otherwise.

| Subphase | Tasks |
|---|---|
| 04.01 Build orchestration | TASK-04.01.001 Native build integration per artifact · TASK-04.01.002 Compiler matrix (MSVC/clang/GCC) in CI · TASK-04.01.003 Linkage/packaging decision records |
| 04.02 C ABI | TASK-04.02.001 Decoder façade (opaque handle, buffers, error codes) · TASK-04.02.002 `bindgen` confinement + ABI version query · TASK-04.02.003 Fuzz + ownership tests |
| 04.03 C++ seams | TASK-04.03.001 `cxx` bridge for the approved kernel · TASK-04.03.002 LLVM evaluation outcome (adopt/reject ADR) · TASK-04.03.003 Sanitizer + benchmark gates |
| 04.04 Native testing | TASK-04.04.001 ABI contract tests · TASK-04.04.002 Memory/error-path tests · TASK-04.04.003 Cross-target native smoke |

- **Deliverables:** tested native seams or recorded rejections; CI builds them on all three OSes. **Dependencies:** 01, 02. **Risks:** RISK-22/23/25 (FFI safety, LLVM churn, toolchain divergence). **Testing:** ASan/UBSan + fuzz + differential fixtures. **Security:** no unchecked pointers; caps inside native loops. **Performance:** benchmark must beat incumbent on named corpus. **Acceptance:** removing a native module leaves a typed unavailable state, not a broken app. **DoD/Exit:** every shipped native byte has licence, provenance, and packaging records.

### PHASE-05 — Binary Loader and Format Intelligence

- **Objective/rationale:** Turn untrusted bytes into normalised, hash-identified images without ever executing them. **Prerequisites:** PHASE-03. **Design/decisions:** registry + sniffing by magic/structure; caps before allocation; hash identity; raw files require explicit analyst arch/base.
- **Current evidence:** ELF/PE/Mach-O/COFF/raw/archive/firmware-text/Wasm/managed foundations, DWARF ingestion, strings/entropy, PE delay-load imports.

| Subphase | Tasks |
|---|---|
| 05.01 Loader core | TASK-05.01.001 Detection sniffing · TASK-05.01.002 Safe streaming/size limits · TASK-05.01.003 Hash/address-space model · TASK-05.01.004 Registry dispatch |
| 05.02 ELF | TASK-05.02.001 ELF32/64 headers/sections/segments · TASK-05.02.002 Symbols/imports/exports · TASK-05.02.003 Relocations/entry/PIE · TASK-05.02.004 DWARF ingestion · TASK-05.02.005 Golden+malformed fixtures |
| 05.03 PE/COFF | TASK-05.03.001 PE headers/sections · TASK-05.03.002 Imports (incl. delay-load)/exports · TASK-05.03.003 Debug-dir/PDB reference · TASK-05.03.004 COFF objects/archives · TASK-05.03.005 Fixtures |
| 05.04 Mach-O | TASK-05.04.001 32/64 + fat slice selection · TASK-05.04.002 Sections/segments/symbols/imports · TASK-05.04.003 Fixtures |
| 05.05 Raw/archives/strings | TASK-05.05.001 Raw loader · TASK-05.05.002 Archive expansion (bounded) · TASK-05.05.003 Strings/entropy · TASK-05.05.004 Intel HEX/S-record · TASK-05.05.005 Fuzz targets + corpus |

- **Deliverables:** format registry with golden/malformed suites. **Dependencies:** 03. **Risks:** hostile-file crash/OOM (RISK-06). **Testing:** goldens + fuzz-smoke stay green. **Security:** parsers are attack surface — caps + fuzz mandatory. **Performance:** parse-throughput baselines per fixture. **Acceptance:** fixture suite green; oversized/hostile inputs → typed errors. **DoD/Exit:** unknown formats open in honest unsupported/hex state.

### PHASE-06 — Architecture Registry and Instruction Processing

- **Objective/rationale:** One normalised instruction model, many providers, measurable agreement. **Prerequisites:** PHASE-03/04. **Design/decisions:** provider trait (decode/ABI/flow); Rust-native and C-backed providers coexist; differential tests gate provider changes.
- **Current evidence:** x86 (iced-class), ARM/AArch64, RISC-V, MIPS/PPC providers; linear/recursive traversal; scored candidates.

| Subphase | Tasks |
|---|---|
| 06.01 Arch core | TASK-06.01.001 Registry + provider trait · TASK-06.01.002 Normalised instruction/operand/flow · TASK-06.01.003 ABI tables · TASK-06.01.004 Endianness/mode model |
| 06.02 x86 | TASK-06.02.001 16/32/64 provider · TASK-06.02.002 Formatter variants (presentation only) · TASK-06.02.003 Flow mapping incl. exception/transactional classes · TASK-06.02.004 Golden + differential tests |
| 06.03 ARM/AArch64 | TASK-06.03.001 C-provider integration · TASK-06.03.002 Thumb mode tracking · TASK-06.03.003 AArch64 semantics notes · TASK-06.03.004 Golden tests |
| 06.04 Traversal | TASK-06.04.001 Linear sweep · TASK-06.04.002 Recursive traversal · TASK-06.04.003 Basic blocks · TASK-06.04.004 Reconciliation/confidence · TASK-06.04.005 Jump-table/indirect heuristics |
| 06.05 RISC-V/MIPS/PPC | TASK-06.05.001 RISC-V provider · TASK-06.05.002 MIPS delay-slot contract · TASK-06.05.003 PowerPC provider · TASK-06.05.004 Per-arch fixture gates |

- **Deliverables:** registry, providers, traversal, capability matrix. **Dependencies:** 04. **Risks:** arch semantic bugs (RISK-07) — goldens + differential required. **Testing:** differential vs reference decoders on corpora. **Security:** decode windows bounded; invalid encodings are typed errors. **Performance:** throughput baselines; bulk-decode caching only when measured. **Acceptance:** providers agree on golden corpora or divergences are documented. **DoD/Exit:** capability matrix (§8/§17) matches tested providers.

### PHASE-07 — Intermediate Representation

- **Objective/rationale:** Give every analysis one architecture-independent semantics layer. **Prerequisites:** PHASE-06. **Design/decisions:** versioned non-SSA IR; SideEffect honesty; provenance/source addresses on ops; lifters per family over the normalised model.
- **Current evidence:** IR schema, x86/ARM lifters, RV32I/RV64I subset lifter, coverage reporting, block-graph isomorphism tests.

| Subphase | Tasks |
|---|---|
| 07.01 IR core | TASK-07.01.001 VarNode/IrOp/Value model · TASK-07.01.002 Schema versioning · TASK-07.01.003 Source-address mapping |
| 07.02 Lifters | TASK-07.02.001 x86 lifter · TASK-07.02.002 ARM/AArch64 lifter · TASK-07.02.003 RISC-V lifter (subset → widen) · TASK-07.02.004 MIPS/PPC lifter decision · TASK-07.02.005 SideEffect/coverage reporting |
| 07.03 Semantics | TASK-07.03.001 Memory/stack/global varnodes · TASK-07.03.002 Cast/width discipline · TASK-07.03.003 Call/branch/return modelling |

- **Deliverables:** IR + lifters + coverage gates. **Dependencies:** 06. **Risks:** lifter gaps silently biasing analysis (mitigated by SideEffect visibility). **Testing:** isomorphism/golden lifts per family. **Security:** lifters consume only normalised instructions. **Performance:** lift throughput baselines. **Acceptance:** coverage reports match fixtures; no dropped semantics. **DoD/Exit:** new provider onboarding requires a lifter decision record.

### PHASE-08 — Static Analysis Engine

- **Objective/rationale:** Recover structure a human/agent can reason over: functions, CFG, xrefs, data-flow, variables, types, search. **Prerequisites:** PHASE-07. **Design/decisions:** incremental passes with scoped invalidation; hypotheses labelled with confidence/rationale; analyst overrides versioned.
- **Current evidence:** CFG/dominators/loops/call graph, reaching-defs + SSA views, xref scanner, variable/type/signature hypotheses, search index, graph publication.

| Subphase | Tasks |
|---|---|
| 08.01 Structure | TASK-08.01.001 Function recovery/scoring · TASK-08.01.002 CFG builder · TASK-08.01.003 Dominators/loops · TASK-08.01.004 Call graph |
| 08.02 Data-flow | TASK-08.02.001 Reaching definitions · TASK-08.02.002 SSA construction · TASK-08.02.003 Constant propagation (sound subset) |
| 08.03 Xrefs/symbols | TASK-08.03.001 Xref scanner · TASK-08.03.002 Indirect-xref honesty rules · TASK-08.03.003 Symbol resolution/demangling |
| 08.04 Types/search | TASK-08.04.001 Variable recovery · TASK-08.04.002 Type inference v1 · TASK-08.04.003 Signature hypotheses · TASK-08.04.004 Search index · TASK-08.04.005 Graph publish/invalidation |

- **Deliverables:** analysis passes + published graph facts. **Dependencies:** 07. **Risks:** whole-program slowness (bounded/incremental passes). **Testing:** per-pass goldens + invalidation tests. **Security:** analysis inputs are normalised facts only. **Performance:** per-pass baselines; partial-state UX when caps hit. **Acceptance:** fixture functions/CFG/xrefs match expected within corpus-stated ratios. **DoD/Exit:** every fact carries provenance/confidence; overrides re-publish correctly.

### PHASE-09 — Decompiler System

- **Objective/rationale:** Useful pseudocode now (adapters), independent decompiler as a gated long-term asset. **Prerequisites:** PHASE-07/08. **Design/decisions:** backend trait + provenance/conflict model; native milestones M1–M8 (§21), each behind adapters until differential evidence promotes it.
- **Current evidence:** Ghidra/Rizin adapter contracts/normalisers, bounded subprocess policy, native M1–M5 experimental path with quality report.

| Subphase | Tasks |
|---|---|
| 09.01 Core | TASK-09.01.001 Backend trait + pseudocode/source-map model · TASK-09.01.002 Provenance/conflict resolution · TASK-09.01.003 Backend discovery/config |
| 09.02 Ghidra | TASK-09.02.001 Headless export (JSON) · TASK-09.02.002 Normaliser · TASK-09.02.003 Batch/timeout/resource handling · TASK-09.02.004 Version-matrix fixtures |
| 09.03 Rizin | TASK-09.03.001 CLI integration · TASK-09.03.002 Normaliser · TASK-09.03.003 Licence gate before redistribution talks |
| 09.04 Native | TASK-09.04.001 M1 regions · TASK-09.04.002 M2 expressions/simplification · TASK-09.04.003 M3 variables · TASK-09.04.004 M4 types · TASK-09.04.005 M5 signatures · TASK-09.04.006 M6 structs/arrays · TASK-09.04.007 M7 emitter quality · TASK-09.04.008 M8 differential hardening |

- **Deliverables:** adapter pseudocode with provenance; experimental native path with quality reports. **Dependencies:** 08. **Risks:** native plateau below adapters (RISK-11) — adapters remain primary until metrics say otherwise. **Testing:** fixture + version-matrix tests; timeout/size caps verified. **Security:** subprocesses argv-safe, bounded, killable. **Performance:** batch/cache by function hash + backend version. **Acceptance:** missing backend → typed unavailable, workstation unaffected. **DoD/Exit:** tier claims (§21) match differential evidence.

### PHASE-10 — Desktop Application Foundation

- **Objective/rationale:** A secure native shell and design system the workspace can grow on. **Prerequisites:** PHASE-03. **Design/decisions:** Tauri thin shell; Lit + strict TS; token-driven themes; typed IPC with runtime guards (§28–§30).
- **Current evidence:** Tauri shell commands, Lit stores/panels, theme/density/font-scale tokens, command palette, workspace layout persistence.

| Subphase | Tasks |
|---|---|
| 10.01 Tokens/base | TASK-10.01.001 Primitive→semantic→component tokens · TASK-10.01.002 Dark + light themes · TASK-10.01.003 Typography/icon system · TASK-10.01.004 Focus/reduced-motion rules |
| 10.02 Components | TASK-10.02.001 Buttons/menus/inputs/dialogs · TASK-10.02.002 Virtual-list primitive · TASK-10.02.003 Status/progress/task components · TASK-10.02.004 Component contract tests |
| 10.03 Shell/workspace | TASK-10.03.001 Docking integration (vanilla, Lit hosting) · TASK-10.03.002 Top bar + real status chips · TASK-10.03.003 Layout persistence/corruption fallback · TASK-10.03.004 Command palette + global search shell |
| 10.04 Settings/a11y | TASK-10.04.001 Settings (theme/density/font/paths) · TASK-10.04.002 Shortcut map · TASK-10.04.003 A11y audit pass |

- **Deliverables:** shell, tokens, component kit, settings. **Dependencies:** 03. **Risks:** WebView variance (RISK-03) — spikes per OS. **Testing:** typecheck/build, keyboard flows, layout corruption tests. **Security:** CSP/capabilities minimal; IPC validated. **Performance:** bundle budgets per chunk; lazy panels. **Acceptance:** shell works with no project and with corrupted layout (fallback, no crash). **DoD/Exit:** every control is a native semantic element with visible focus.


### PHASE-11 — Premium Reverse Engineering Workspace

- **Objective/rationale:** The analyst’s daily surface: synchronised editors/explorers/inspectors at workstation density. **Prerequisites:** PHASE-10. **Design/decisions:** virtualized viewers, bounded detail queries with truncation flags, single selection model across views, full §31 state matrix per panel.
- **Current evidence:** assembly/pseudocode/hex/graph/project/centre panels, selection/bookmark state, command routing exist; virtualisation/perf gates remain.

| Subphase | Tasks |
|---|---|
| 11.01 Assembly | TASK-11.01.001 Editor host + decorations · TASK-11.01.002 Range-window fetching · TASK-11.01.003 Xref/comment/bookmark markers · TASK-11.01.004 Selection/sync model |
| 11.02 Pseudocode | TASK-11.02.001 Pseudocode view + provenance banner · TASK-11.02.002 Source-map sync · TASK-11.02.003 Type/variable linking · TASK-11.02.004 Backend-unavailable state |
| 11.03 Hex/explorers | TASK-11.03.001 Virtualised hex · TASK-11.03.002 Function/symbol/import/export/string explorers · TASK-11.03.003 Inspectors · TASK-11.03.004 Annotation/bookmark editing |
| 11.04 Polish | TASK-11.04.001 State-matrix sweep · TASK-11.04.002 Perf profiling/fixes · TASK-11.04.003 Keyboard-flow completion |

- **Deliverables:** workspace panels over real service data. **Dependencies:** 09, 10. **Risks:** huge-view jank (virtualise/decimate). **Testing:** DOM-node/bundle budgets per §33. **Security:** editors never execute inspected content. **Performance:** range fetching proven on large fixtures. **Acceptance:** §34 budgets measured on fixtures; every panel passes its state matrix. **DoD/Exit:** no panel renders invented data in any state.

### PHASE-12 — Advanced Visualization

- **Objective/rationale:** Graphs an analyst can actually navigate at scale: CFG, call, data-flow, knowledge graph. **Prerequisites:** PHASE-08/11. **Design/decisions:** benchmark-gated renderer choice (Canvas small / WebGL large); decimation with explicit slice messaging; deterministic layouts where claimed.
- **Current evidence:** graph view exists; large-graph optimisation and renderer ratification remain open.

| Subphase | Tasks |
|---|---|
| 12.01 CFG/call graph | TASK-12.01.001 CFG view · TASK-12.01.002 Call-graph view · TASK-12.01.003 Node→panel navigation |
| 12.02 Knowledge graph | TASK-12.02.001 Relation-kind filtering · TASK-12.02.002 Graph search · TASK-12.02.003 Provenance/confidence encoding |
| 12.03 Rendering | TASK-12.03.001 Renderer benchmark (Canvas vs WebGL) · TASK-12.03.002 Decimation/slicing · TASK-12.03.003 Layout algorithms |

- **Deliverables:** navigable graph surfaces with budgets. **Dependencies:** 08, 11. **Risks:** RISK-13 (huge-graph jank). **Testing:** large-fixture interaction timings. **Security:** graph data is normalised facts only. **Performance:** budgets enforced; degrade mode, never freeze. **Acceptance:** 10⁵-node-class fixtures remain interactive or slice explicitly. **DoD/Exit:** renderer choice backed by recorded benchmark ADR.

### PHASE-13 — MCP Infrastructure

- **Objective/rationale:** External agents drive the real workbench safely (§25). **Prerequisites:** PHASE-03/10. **Design/decisions:** STDIO default; HTTP loopback+token opt-in; tiered tools with approval; `rmcp` adoption decided by spike (§25).
- **Current evidence:** embedded MCP protocol/server, tier gate, diff/indicator tools, monitor panel; conformance must be re-run per release.

| Subphase | Tasks |
|---|---|
| 13.01 Protocol core | TASK-13.01.001 SDK-vs-hand-rolled spike (adopt/reject ADR) · TASK-13.01.002 Negotiation + pinned revisions · TASK-13.01.003 STDIO transport · TASK-13.01.004 Session/project binding · TASK-13.01.005 Cancel/progress/structured errors |
| 13.02 Tools/resources/prompts | TASK-13.02.001 Project/binary tools · TASK-13.02.002 Function/analysis tools · TASK-13.02.003 Mutating tools (approval-gated) · TASK-13.02.004 Resources · TASK-13.02.005 Prompts |
| 13.03 Security | TASK-13.03.001 Tier metadata + gate · TASK-13.03.002 Approval UX wiring · TASK-13.03.003 Audit log · TASK-13.03.004 Streamable HTTP (loopback, token, off-default) · TASK-13.03.005 Headless server binary |
| 13.04 Interop | TASK-13.04.001 OpenCode integration test · TASK-13.04.002 Second-client generic test · TASK-13.04.003 Contract snapshots + conformance report |

- **Deliverables:** conformant MCP server with audited tiers. **Dependencies:** 03. **Risks:** spec/SDK drift (RISK-01) — pin + snapshot. **Testing:** schema snapshots on every contract change. **Security:** clients cannot forge tiers; output caps verified. **Performance:** list/get latency budgets on fixtures. **Acceptance:** OpenCode + second client pass; modify tiers provably approval-gated. **DoD/Exit:** conformance report published in-repo.

### PHASE-14 — AI Intelligence Layer

- **Objective/rationale:** Evidence-first AI that makes analysis understandable without fabricating it (§24). **Prerequisites:** PHASE-08/09/13. **Design/decisions:** provider trait (Ollama/OpenAI-compatible), bounded context packs with citations, hallucination validation, single-lead agents first.
- **Current evidence:** ai-core/providers/agents foundations, evidence context packs, unsupported-claim handling, investigator panel.

| Subphase | Tasks |
|---|---|
| 14.01 Core | TASK-14.01.001 Provider trait + capability probe · TASK-14.01.002 Context/evidence engine · TASK-14.01.003 Conversation/finding persistence |
| 14.02 Providers | TASK-14.02.001 Ollama/local adapter · TASK-14.02.002 OpenAI-compatible adapter · TASK-14.02.003 Disclosure/budget UX |
| 14.03 Investigator | TASK-14.03.001 Binary investigator · TASK-14.03.002 Function deep-dive · TASK-14.03.003 Pattern workflows · TASK-14.03.004 Report generation |
| 14.04 Quality | TASK-14.04.001 Golden eval suite (mock CI + optional live runs) · TASK-14.04.002 Hallucination-flagging validation · TASK-14.04.003 Multi-agent decision gate |

- **Deliverables:** investigator workflows with cited evidence. **Dependencies:** 13. **Risks:** hallucination (RISK-15), prompt injection (RISK-14) — validation layer + data labelling. **Testing:** fake-address injection must trip flagging; insufficient-evidence honesty tests. **Security:** secrets only at call boundary; external-data disclosure explicit. **Performance:** token budgets; streaming render without jank. **Acceptance:** every observed claim resolves evidence in evals. **DoD/Exit:** no finding persists without resolvable citations.

### PHASE-15 — Dynamic Analysis

- **Objective/rationale:** Runtime evidence under consent and isolation (§22). **Prerequisites:** PHASE-03/10. **Design/decisions:** session trait, sandbox manager, DAP framing/client, capability probes that never infer support from unprobed tools.
- **Current evidence:** consent/sandbox/instrumentation contracts, DAP codec/client, runtime evidence controller, debugger UI; real backend execution unverified.

| Subphase | Tasks |
|---|---|
| 15.01 Core/sandbox | TASK-15.01.001 Session trait + event model · TASK-15.01.002 Sandbox hardening + consent flow · TASK-15.01.003 Evidence write-back |
| 15.02 Backends | TASK-15.02.001 GDB adapter · TASK-15.02.002 LLDB-DAP adapter · TASK-15.02.003 Frida adapter · TASK-15.02.004 DAP-generic mapping · TASK-15.02.005 Windows backend spike → scope ADR |
| 15.03 UI | TASK-15.03.001 Registers/stack/threads/modules · TASK-15.03.002 Breakpoints/watchpoints where supported · TASK-15.03.003 Memory inspector/snapshots · TASK-15.03.004 Trace viewer |

- **Deliverables:** consented dynamic sessions with evidence export. **Dependencies:** 03, 10. **Risks:** sandbox escape (RISK-16) — least privilege + audits + kill switches. **Testing:** §22 isolation checklist as tests per claimed platform. **Security:** no execution without exact approved consent; backend untouched pre-approval (proven by test doubles). **Performance:** trace/memory caps enforced. **Acceptance:** capability matrix equals tested matrix. **DoD/Exit:** each claimed backend/platform cell has fixture evidence.

### PHASE-16 — Advanced Reverse Engineering

- **Objective/rationale:** Diff, signatures, security intelligence, and format deepening that earns “advanced” honestly. **Prerequisites:** PHASE-05–09. **Design/decisions:** structural diff first (semantic similarity is research); indicators are evidence-backed hypotheses, never verdicts; signature packs are untrusted bounded data.
- **Current evidence:** structural diff, indicators/signatures/YARA-subset foundations, Intel HEX/S-record, Wasm/managed metadata parsers.

| Subphase | Tasks |
|---|---|
| 16.01 Diff | TASK-16.01.001 File/function structural diff · TASK-16.01.002 CFG-aware matching · TASK-16.01.003 Diff UI/navigation · TASK-16.01.004 Semantic-similarity spike |
| 16.02 Signatures/ID | TASK-16.02.001 Library/compiler ID · TASK-16.02.002 Packer indicators · TASK-16.02.003 Signature DB + YARA-class matching · TASK-16.02.004 Custom signature import |
| 16.03 Security intelligence | TASK-16.03.001 Crypto-pattern indicators · TASK-16.03.002 Suspicious-behaviour static report · TASK-16.03.003 Anti-analysis indicators |
| 16.04 Formats deepening | TASK-16.04.001 Firmware filesystems (selected) · TASK-16.04.002 .NET IL deepening · TASK-16.04.003 Java/DEX/APK deepening · TASK-16.04.004 Wasm analysis views · TASK-16.04.005 PDB/Breakpad ingestion |

- **Deliverables:** diff/intelligence passes + UI/MCP surfaces. **Dependencies:** 08, 09. **Risks:** false-positive indicators (RISK-17) — corpus-driven retuning. **Testing:** bounded/incremental large-pair diff; malformed signature rejection. **Security:** parsers/matchers fuzz-gated. **Performance:** large-pair budgets. **Acceptance:** indicators cite evidence; corpus ratios published per rule set. **DoD/Exit:** no indicator renders as a verdict.

### PHASE-17 — Plugin and Automation Ecosystem

- **Objective/rationale:** Extensibility without surrendering the security model (§26). **Prerequisites:** PHASE-03/13. **Design/decisions:** stable `plugin-api` v1; Wasmtime guests deny-by-default; native-trusted explicit; Python scripting as bounded sidecar seam.
- **Current evidence:** manifest/permission/lifecycle/scripting policy foundations and Plugin Manager UI; guest/native/Python execution not claimed.

| Subphase | Tasks |
|---|---|
| 17.01 API/runtime | TASK-17.01.001 Manifest/schema hardening · TASK-17.01.002 Wasmtime host + fuel/memory/time limits · TASK-17.01.003 Capability registry glue to services |
| 17.02 Lifecycle/UI | TASK-17.02.001 Discover/validate/install/disable/update · TASK-17.02.002 Permission prompts + manager UI · TASK-17.02.003 Native trusted loader (isolated, documented risk) |
| 17.03 SDK/examples | TASK-17.03.001 Rust SDK · TASK-17.03.002 Example format plugin · TASK-17.03.003 Example analysis plugin · TASK-17.03.004 Example UI panel plugin |
| 17.04 Scripting | TASK-17.04.001 Python automation (= MCP parity) · TASK-17.04.002 Sandbox/logging/redaction · TASK-17.04.003 Cookbook docs |

- **Deliverables:** sandboxed example plugins (format+analysis+UI) sharing one malicious-fixture containment suite. **Dependencies:** 13. **Risks:** WASI churn (RISK-18) — pin + isolate; native crash leakage documented. **Testing:** FS/net/env denied-by-default suite, resource-limit kill tests, manifest fuzz. **Security:** permission-prompt integrity (what you approve is what runs). **Performance:** plugin-call overhead measured; fuel budgets ratified. **Acceptance:** examples run sandboxed; malicious fixture contained. **DoD/Exit:** SDK v1 docs + semver policy published in-repo.

### PHASE-18 — Performance, Security and Quality Engineering

- **Objective/rationale:** Convert features into a product: budgets, campaigns, audits, accuracy, reliability (§33–§38). **Prerequisites:** PHASE-05–17 foundations. **Design/decisions:** baselines → ratified CI budgets; nightly fuzz; external-style internal audit; differential corpus widening; pass/fail/unavailable honesty everywhere.
- **Current evidence:** performance-core budgets, security-audit checks, manifest/binary fuzz-smoke, boundary gates, Engineering Health UI, 8-target CI core checks.

| Subphase | Tasks |
|---|---|
| 18.01 Perf | TASK-18.01.001 Baseline→budget ratification · TASK-18.01.002 Rust hot-path optimisation · TASK-18.01.003 Frontend render/IPC optimisation · TASK-18.01.004 Large-graph/project stress |
| 18.02 Security | TASK-18.02.001 Fuzz campaigns (parsers/decoders/manifests/FFI) · TASK-18.02.002 Audit + fixes (parsers/MCP/sandbox/plugins/IPC/CSP/deps) · TASK-18.02.003 Dependency/licence re-audit |
| 18.03 Accuracy | TASK-18.03.001 Differential corpus widening · TASK-18.03.002 Native decompiler M4–M8 maturation + eval · TASK-18.03.003 Tier-claims review (§4.2) |
| 18.04 Reliability | TASK-18.04.001 Cross-platform matrix execution · TASK-18.04.002 Crash-recovery/corruption drills · TASK-18.04.003 Defect burn-down |

- **Deliverables:** perf report + CI budgets, differential report, audit closures/waivers, recovery evidence. **Dependencies:** all engine phases. **Risks:** late perf debt (RISK-19). **Testing:** §36 matrix executed. **Security:** audit items closed or ADR-waived. **Performance:** regression = release blocker. **Acceptance:** §46 release gate measurable. **DoD/Exit:** budgets green in CI on named corpora; tiers match evidence.

### PHASE-19 — Build, Packaging and Distribution

- **Objective/rationale:** Real installable artifacts on native runners with signing/notarisation (§39–§43). **Prerequisites:** PHASE-04/10/18. **Design/decisions:** Tauri bundler per OS; native-runner builds; signed-only stable promotion; SBOM/hash/provenance per artifact.
- **Current evidence:** fail-closed release contracts, support-bundle contract, CI desktop-target checks; no signed installer evidence yet.

| Subphase | Tasks |
|---|---|
| 19.01 Packaging | TASK-19.01.001 Linux `.deb`/`.rpm`/AppImage · TASK-19.01.002 Windows NSIS `.exe` + WiX `.msi` + signing · TASK-19.01.003 macOS `.app`/`.dmg` (+`.pkg` if justified) + signing/notarisation · TASK-19.01.004 Reproducible-build report · TASK-19.01.005 Native runtime bundling (DLL/dylib/.so) verification |
| 19.02 Distribution | TASK-19.02.001 Signed updater + channels · TASK-19.02.002 SBOM + hash publication · TASK-19.02.003 Backend guided-setup UX |
| 19.03 Release quality | TASK-19.03.001 Install/upgrade/uninstall matrix · TASK-19.03.002 Updater rollback test · TASK-19.03.003 Startup/import/MCP/native-load smoke |

- **Deliverables:** signed packages per claimed target with evidence records. **Dependencies:** 04, 18. **Risks:** signing lead times (RISK-20), updater trust. **Testing:** clean-runner install matrices. **Security:** signed artifacts + hashes published. **Performance:** release-build cold-start smoke on min-spec profile. **Acceptance:** §46 release gate. **DoD/Exit:** every artifact traceable to commit + workflow + hashes.

### PHASE-20 — Production Readiness and Long-Term Evolution

- **Objective/rationale:** Operate RAVEL as a supportable product and keep earning independence (§3, §50–§52). **Prerequisites:** PHASE-19. **Design/decisions:** local-first operations, evidence/case portability, tier-honest notes, debt-sprint cadence, research pull-through.
- **Current evidence:** release runbook, user guide, support policy, case-bundle save/load, Release Center/Evidence Cabinet foundations.

| Subphase | Tasks |
|---|---|
| 20.01 Operations | TASK-20.01.001 Release evidence ledger · TASK-20.01.002 Support-bundle drills · TASK-20.01.003 Rollback/channel operations |
| 20.02 Workbench | TASK-20.02.001 Evidence notebook persistence · TASK-20.02.002 Case export/import + migration corpus · TASK-20.02.003 Arbitrary-path export UX |
| 20.03 Docs/support | TASK-20.03.001 User guide upkeep · TASK-20.03.002 SDK/developer docs · TASK-20.03.003 Support policy + issue triage · TASK-20.03.004 Beta programme + feedback loop |
| 20.04 Evolution | TASK-20.04.001 Release-candidate freeze process · TASK-20.04.002 Tier-honest release notes · TASK-20.04.003 Maintenance roadmap (§53) adoption · TASK-20.04.004 Engine-independence review |

- **Deliverables:** supportable releases, operations docs, maintenance cadence. **Dependencies:** 19. **Risks:** evidence-export leakage, schema drift, support over-collection (redaction/caps/migration tests). **Testing:** redaction drills, compatibility corpus, recovery drills. **Security:** support/update trust boundaries maintained. **Performance:** sustained budgets per train. **Acceptance:** beta feedback triaged into roadmap; docs complete. **DoD/Exit:** LTS/support windows honoured; research backlog reprioritised with evidence.

### 45.1 Execution-grade decomposition — atomic tasks, evidence, gates

Reading rule: §45 states phase contracts; this annex states the atomic work. Reused TASK IDs are split into their verifiable verbs. “Evidence” is the artifact an auditor inspects at exit; a task without its evidence artifact is not done, regardless of code written.

#### PHASE-00 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 00.01 | Interview ≥3 analyst personas per §6 · map each workflow to REQ/NFR IDs · record rejected workflows with reasons | Persona/workflow matrix | Every REQ traces to a §45 phase |
| 00.02 | Execute parser spike on host ELF + garbage input · execute decoder spike (size/mnemonic/flow) · execute MCP negotiation spike · measure SQLite WAL write/read on scheduler thread · record LLVM/Capstone/`cxx` build-time + size deltas | Spike reports with command outputs | No licence/version claim without upstream citation |
| 00.03 | Ratify ownership matrix (Rust/C++/C may/may-not) · freeze instruction/IR/graph field lists · freeze wire-error codes | ADR set + schema tables | §14 FFI rules signed off |
| 00.04 | Threat-model per trust boundary · licence table per dependency incl. native libs · trademark/authorised-use note | Threat model + licence report | Zero “licence assumed” rows |
| 00.05 | Define 3 hardware profiles · define 8-target matrix cells · seed licence-clean fixtures (hello/algo/structs/imports/rust/go/medium/raw/malformed) · define JSON baseline schema | Baseline plan + corpus manifest | Every benchmark class has a fixture owner |

#### PHASE-01 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 01.01 | Draw ownership matrix per subsystem · freeze provider trait signatures · freeze capability-probe result type · freeze run/provenance identity | ADR + contract tables | Domain crates compile without vendor types |
| 01.02 | Implement one `cxx` call end-to-end (buffer in/out, error path) · implement one C ABI decoder call (handle lifecycle, oversized buffer, error buffer) · run both under sanitizers · measure seam overhead vs in-process baseline | Spike benchmark + sanitizer logs | Overhead ~zero for slice APIs; leaks = 0 in tests |
| 01.03 | Freeze IPC error codes + retryable matrix · freeze MCP tier definitions · freeze plugin capability enum | Contract snapshots | Snapshot tests pass; tier forgery test fails closed |

#### PHASE-02 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 02.01 | Pin core MSRV + shell toolchain separately · commit lockfiles · enable boundary checker in CI · set release symbols/strip policy | CI green on clean clone | Fresh-clone command succeeds unaided |
| 02.02 | Typed errors on every public boundary · audit+redaction on all log paths · config validation rejects zero/oversized limits · scheduler queue-full + cancellation tests | Test output + log-redaction fixtures | No secret/path leakage in captured logs |
| 02.03 | Migration up/down/up on in-memory + file DB · WAL checkpoint + integrity_check on dirty shutdown · pre-migration backup pruning (keep last 3) | Migration test log | Corrupt-header fixture → typed error, no panic |
| 02.04 | CI stages: fmt/clippy/test/deny/boundary/frontend/audit · bench smoke JSON committed | CI run link + baseline JSON | Baseline names profile + toolchain + corpus |

#### PHASE-03 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 03.01 | Ping without project · create/open/close round-trip · layout save/load incl. oversized + non-object rejection · audit rows per mutation | Service integration tests | Wrong-tier mutation denied with audit |
| 03.02 | Image insert/list/detail with pagination honesty · symbol/string counts exact vs page · run-id provenance on every fact | Flow tests vs fixtures | Totals == stored counts on goldens |
| 03.03 | Cancel in-flight disassembly · queue-full surfaces LIMIT_EXCEEDED · backend-missing → typed UNSUPPORTED, project still usable | Cancellation test log | No orphan tasks after cancel/quit |

#### PHASE-04 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 04.01 | One build owner per native artifact (recorded) · MSVC/clang/GCC matrix builds · static-vs-dynamic linkage per artifact with runtime-dep list | Build matrix log + linkage records | No installer needs dev-machine libraries |
| 04.02 | C ABI: opaque handle create/destroy · length-delimited buffers · error-code mapping · ABI version query · fuzz entry points with truncated buffers | ABI tests + fuzz report | ASan/UBSan clean; double-free impossible by construction |
| 04.03 | `cxx` kernel benchmark vs Rust incumbent on named corpus · LLVM spike: build time/size/API-churn report · adopt/reject ADR per candidate | Benchmark JSON + ADR | C++ kept only with material measured win |
| 04.04 | Cross-target native smoke (load + one decode) per OS · symbol-export audit of shipped binaries | Smoke logs per target | Missing native lib → typed unavailable, app still opens |

#### PHASE-05 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 05.01 | Sniff by magic+structure per format · reject lying sizes with typed PARSE · hash identity stable across reimport | Golden + malformed suites | Extension-only spoof fixtures refused |
| 05.02 | ELF: segments/sections · symtab+dynsym · relocations · entry/PIE · DWARF lines/symbols where present | ELF golden diff vs expected JSON | Stripped fixture reports missing DWARF honestly |
| 05.03 | PE: sections · imports · delay-load imports · exports · entry RVA · PDB reference note · COFF objects · archives | PE golden incl. delay-load names | Delay-load binding distinct from import |
| 05.04 | Mach-O thin/fat slice selection · offset/size bounds on fat headers · symbols/imports per slice | Fat-fixture tests | Corrupt fat offsets → typed error |
| 05.05 | Raw base/arch explicit · archive recursion/count caps · ASCII+UTF-16 strings + entropy · HEX/S-record checksums · 600-case mutation smoke per parser | Fuzz-smoke reports | Zero panics; caps produce LIMIT errors |

#### PHASE-06 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 06.02 | x86 16/32/64 decode windows · Intel/AT&T presentation-only proof · flow classes incl. exception/transactional · Capstone differential on sample + corpus slice | Differential report (size/mnemonic/flow exact) | Divergences classified per §33.1 |
| 06.03 | ARM vs Thumb mode tracking · AArch64 branch target absolutisation · golden branch/call cases | Golden suite | Mode-flip fixture decodes correctly or errors typed |
| 06.04 | Linear sweep resync rules · recursive traversal caps · block construction · candidate scoring rationale persisted | Traversal tests + cap tests | Truncation flags honest; no unbounded queue |
| 06.05 | RISC-V compressed decode · MIPS delay-slot contract · PPC BE/LE honesty · per-arch capability rows updated | Arch support matrix diff | Unsupported arch → reasoned UI state |

#### PHASE-07 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 07.01 | VarNode width/key discipline · IR schema version on every function · source-address on every op | Schema round-trip tests | Width-mixed fixtures preserve widths |
| 07.02 | x86 lifter goldens · ARM lifter goldens · RV32I/RV64I subset goldens (ALU/load/store/branch/call/ret) · SideEffect coverage per lifter | Coverage table per arch | Unmodelled ops visible; coverage <1.0 disclosed |
| 07.03 | Load sign/zero-extension casts · stack/global/mem classification · call args/rets from ABI slots | Lift goldens incl. `lb` vs `lbu` | Extension-kind mismatch = test failure |

#### PHASE-08 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 08.01 | Function candidates scored with rationale · CFG dominators/loops on goldens · call-graph edges only from lifted calls | CFG golden ratios (edges X/Y on corpus vN) | No edge without provenance |
| 08.02 | Reaching-defs on fixtures · SSA phi placement explicit · constant-propagation soundness cases (must not fold divisions by zero) | Data-flow test log | Unsound fold fixture stays unfolded |
| 08.03 | Xref kinds per source · unresolved-indirect count surfaced · demangling conservative (bad names untouched) | Xref golden + demangle tests | Indirect sites never guessed |
| 08.04 | Variable recovery (stack/global/register) · type hypotheses with rationale · signature from ABI slots · search pagination exact totals · override re-publication | Type/search tests | Hypothesis ≠ fact in every UI/MCP surface |

#### PHASE-09 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 09.01 | Backend trait + request/policy · provenance conflict cases (analyst wins) · discovery without PATH searching | Contract tests | Missing backend → UNSUPPORTED, UI usable |
| 09.02 | Ghidra export fixture normalize · timeout/output-cap kills · version-matrix rows per Ghidra release | Adapter fixture suite | Oversized output → LIMIT, process killed |
| 09.03 | Rizin argv-safe invocation · normaliser goldens · licence gate record before any bundling talk | Adapter tests + licence note | No shell interpolation anywhere |
| 09.04 | M1 regions on CFG goldens · M2 safe folds only (div-by-zero untouched) · M3 variables · M4 types · M5 signatures · M6 struct/array heuristics (labelled) · M7 emitter readability sample · M8 differential vs adapters per corpus | Quality report + differential ratios | Native stays experimental until M8 evidence |

#### PHASE-10 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 10.01 | Token swap dark↔light with contrast audit · font-scale/density independence · reduced-motion disables transitions | Theme audit screenshots + contrast table | Both themes pass text/border/focus contrast |
| 10.02 | Native button/input/dialog semantics · virtual list with keyboard model · progress/status components with live regions | Component tests (keyboard-only pass) | Every control labelled; focus never obscured |
| 10.03 | Dock/panel hosting smoke · layout corruption → fallback default · command palette filter + arrow/enter/esc flows | Shell integration tests | Corrupt layout fixture opens without crash |
| 10.04 | Settings round-trip through service · shortcut map complete vs implemented commands · a11y pass (focus order, names, states) | A11y checklist signed | 100% commands keyboard-reachable |

#### PHASE-11 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 11.01 | Assembly range fetch (page boundaries exact) · decorations from real xrefs/bookmarks · selection sync to pseudocode/graph by RVA | Sync integration test | Sync by RVA survives re-analysis |
| 11.02 | Provenance banner per backend · source-map both directions · unavailable-backend panel state | Pseudocode panel tests | Experimental flag visible when native |
| 11.03 | Hex windowed rendering · explorer pagination honesty · inspector bounded detail · annotation edit round-trip | Detail-query tests | Truncated flags match totals |
| 11.04 | State-matrix sweep per panel (loading/empty/error/partial/unavailable/success) · scroll jank profile on large fixture · keyboard-only task completion | State audit + perf JSON | No blank/placeholder state anywhere |

#### PHASE-12 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 12.01 | CFG view from published blocks · call-graph from lifted calls only · node click → editor sync | Graph integration test | Clicking a node lands on exact RVA |
| 12.02 | Relation/confidence/provenance filters · graph search by symbol/RVA · slice disclosure when decimated | Filter test screenshots | Filtered-out data is disclosed, not hidden silently |
| 12.03 | Renderer benchmark (DOM/Canvas/WebGL) on 1k/10k/100k-node fixtures · decimation strategy · deterministic layout seeds | Benchmark JSON + ADR | Renderer choice follows measured ceiling |

#### PHASE-13 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 13.01 | Protocol pin + negotiation refusal cases · STDIO framing/fragmentation · session binds exactly one project · cancel mid-tool hygiene | Protocol test suite | Unpinned revision rejected; no partial writes on cancel |
| 13.02 | Read tools schema snapshots · modify tools approval-gated · resources/prompts snapshots · output caps per tool | Snapshot diffs in CI | Schema change without snapshot update = CI red |
| 13.03 | Tier forgery attempts fail · audit row per call (actor/tool/tier/decision) · HTTP loopback+token negative tests | Security test log | Denied calls never reach backend (proven by counters) |
| 13.04 | OpenCode init/list/call smoke · second generic client smoke · conformance report regenerated | Conformance report | Both clients green on same build |

#### PHASE-14 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 14.01 | Provider capability probe (no fake “connected”) · context pack byte/token caps + truncation flags · finding persistence with evidence ids | Context-pack tests | Oversized pack truncates with disclosure |
| 14.02 | Ollama adapter mapping + usage · OpenAI-compatible adapter secret-at-boundary · disclosure summary before first external send | Adapter tests (mocked transports) | Secret never in logs/prompts fixtures |
| 14.03 | Binary investigator on fixtures · function deep-dive citations · pattern workflows labelled hypotheses · report export bounded/redacted | Eval suite vN ratios | Insufficient-evidence fixture → honest no-claim |
| 14.04 | Fake-address injection trips validator · calibration sample per producer · multi-agent only with measured gain | Hallucination test log | Unresolvable citation quarantines finding |

#### PHASE-15 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 15.01 | Consent exactly-bound session · traversal/oversized-limit rejection · detached session cannot fabricate events · stop cleans up backend | Session controller tests | Controller never calls backend pre-approval |
| 15.02 | GDB spec + probe matrix · LLDB/DAP codec fragmentation · Frida licence/scope record · Windows spike ADR · DAP correlation/timeout handling | Adapter unit suites | Unprobed cell stays Unknown in matrix |
| 15.03 | Registers/stack/threads from real events only · breakpoints per backend truth · memory snapshot caps · trace viewer with gaps disclosed | Debugger panel tests | Unsupported feature shows reason, not zeros |

#### PHASE-16 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 16.01 | Structural diff (changed/added/removed) · relocation fingerprint matching · unbounded-input rejection | Diff goldens | Relocated-exact match proven; fuzzy labelled |
| 16.02 | Compiler/library ID with evidence · packer indicators (entropy/imports/sections) · signature-pack validation before matching · custom import caps | Indicator tests | Invalid pack rejected pre-match |
| 16.03 | Crypto-pattern indicators · anti-analysis indicators · suspicious-behaviour report sections cite facts | Indicator eval ratios | High entropy alone = low confidence only |
| 16.04 | Firmware FS extraction bounded · .NET/Java/Wasm metadata deepening per corpus · PDB reference ingestion decision | Format goldens | Recognised-but-malformed headers typed-error |

#### PHASE-17 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 17.01 | Manifest validation battery (API/licence/entry/limits) · mutation fuzz smoke · Wasmtime pin + host limits spike | Manifest test + fuzz report | Bad API/native-without-ack rejected |
| 17.02 | Stage→approve→enable→invoke→disable lifecycle · capability intersection cases · resource-exhaustion → Failed + audit · native-approval gate | Lifecycle tests | Unapproved capability never effective |
| 17.03 | Format example plugin manifest + fixture executor · analysis example · UI-panel example (contract-level until host lands) | Example validation tests | Examples labelled by runtime truth |
| 17.04 | Script allowlist/deny FS+net · output/timeout terminal states · secret redaction · cookbook examples vs MCP parity table | Scripting tests | Denied requests never reach runner |

#### PHASE-18 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 18.01 | Baseline JSON per profile/corpus · ratified budgets into CI · hot-path profile→fix→remeasure triples · large-project stress (graph + project) | Perf report + CI budget diff | Regression blocks merge per tolerance |
| 18.02 | Nightly fuzz campaigns (parsers/decoders/manifests/FFI) with crash triage SLA · audit fix/waive ledger · dependency+licence re-audit | Fuzz dashboard + audit ledger | Open criticals block release gate |
| 18.03 | Differential corpus widening per arch/format · decompiler M6–M8 evals · tier-claims review meeting + matrix diff | Differential report | Tier moves only with corpus ratios |
| 18.04 | Cross-platform execution matrix rows · corruption/recovery drills (DB + layout + journal) · defect burn-down list | Drill logs per target | Recovery never executes target code |

#### PHASE-19 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 19.01 | Linux deb/rpm/AppImage per arch · Windows NSIS+MSI per arch (WebView2 mode recorded) · macOS app/dmg per arch (+pkg only if justified) · native runtime bundling audit (ldd/otool/dumpbin evidence) | Package hashes + dependency lists | No dev-library leakage in clean-room install |
| 19.02 | Sign Windows artifacts · sign+notarise macOS (staple verify) · signed updater manifests · SBOM + checksum publication | Signature/notary verification logs | Unsigned stable candidate refused by policy |
| 19.03 | Install→launch→import→analyse→MCP smoke→upgrade→rollback→uninstall per claimed target | Clean-runner matrix transcript | Any red row removes that target from “supported” |

#### PHASE-20 — atomic decomposition

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 20.01 | Evidence ledger review per train · support-bundle redaction drill (seeded secrets must not survive) · rollback rehearsal from retained artifact | Drill records | Seeded-secret scan of bundle = clean |
| 20.02 | Notebook persistence migrations · case schema compatibility corpus (old bundles load or fail typed) · arbitrary-path export with traversal rejection + overwrite confirm | Compatibility test log | Unsupported schema → typed refusal, data kept |
| 20.03 | User-guide accuracy pass vs shipped UI · SDK docs vs `plugin-api` types · support triage SLA exercise · beta feedback labelling (bug/UX/accuracy) | Docs checklist + triage log | Docs screenshots match shipped build |
| 20.04 | RC freeze criteria · tier-honest notes from matrix diff · LTS/backport plan · engine-independence drill (disable each optional backend in turn) | Release record | Notes contain zero untested-target claims |

**Lightweight budget workflow (all phases).** Each phase that touches startup, parsing, rendering, IPC, graph, or packaging must attach its baseline JSON and name the budget it feeds. Budgets are ratified only in PHASE-18 from multi-run medians on the three reference profiles; until then they are tracked warnings. A feature that cannot name its cost (bytes, ms, nodes, tokens, fuel) is not finished.

## 46. Acceptance Criteria

- **MVP gate (end of PHASE-11/13):** REQ-G1…G6/G10 demonstrated on fixture corpus; NFR-G2 fuzz-smoke green; MCP tier tests pass; no §31 state missing for shipped panels.
- **AI gate (PHASE-14):** every observed claim in evals resolves evidence; hallucination flagging fires on injected fake addresses; T2+ approvals enforced.
- **Dynamic gate (PHASE-15):** isolation checklist passes as tests on each claimed platform; capability matrix equals tested matrix.
- **Release gate (PHASE-18/19/20):**§33/§37 budgets green in CI; differential report published internally and §4.2 tiers match it; security audit closed or ADR-waived; install/upgrade/uninstall matrix green on claimed targets; docs complete. Any criterion failing means the release is **not** claimed ready.
- Measurement honesty: success reported as corpus ratios with corpus description (e.g., “CFG edges: X/Y on corpus vN”), never universal percentages.

## 47. Definition of Done

A task is done only with: implementation + tests (unit/integration/differential as applicable), error paths handled (no swallowed errors), docs/rustdoc where public, UI wired where applicable (no orphan backend), security review for parser/executor/MCP/plugin/FFI surfaces, acceptance evidence linked (test/benchmark/diff/install records), and capability-tier/roadmap updates. A phase additionally requires: deliverables checked against §45, subphase exit evidence linked, ADR amendments filed for changed decisions, truth matrices (§8, §38) updated, and risks re-scored (§48).

## 48. Risk Register

| ID | Risk | L/I | Mitigation (phase) | Contingency |
|---|---|---|---|---|
| RISK-01 | MCP spec/SDK drift | M/H | Pin revision; isolation behind facade traits (00, 13) | Hand-rolled spec implementation behind same trait |
| RISK-02 | Licence traps (Rizin parts, Frida, native libs, LLVM deps) | M/H | Licence audit before adoption (00, 04, 18) | Ship without that component; document |
| RISK-03 | WebView variance kills UX features | H/M | Per-OS spikes + matrix (10, 18) | Downgrade features per platform honestly |
| RISK-04 | Crate sprawl / circular deps | M/M | Boundary CI (02) | Merge crates; lint rules |
| RISK-05 | Runtime friction (services ↔ shell ↔ workers) | M/M | Dedicated service threads, short transactions (02, 03) | Re-thread seams; keep facade |
| RISK-06 | Hostile-file parser crash/OOM | M/H | Bounds + fuzz from PHASE-05 | Parser subprocess isolation (research) |
| RISK-07 | Arch semantic bugs (Thumb, delay slots, RV modes) | M/H | Goldens + differential (06) | Narrow arch claim with reason |
| RISK-08 | IR lifter gaps | M/M | SideEffect visibility + coverage (07) | Adapters carry critical paths; label gaps |
| RISK-09 | Whole-program analysis too slow | M/M | Incremental passes; budgets (08, 18) | Scope-limited passes + partial UX |
| RISK-10 | External backend fragility (Ghidra/Rizin) | M/M | Version matrix; subprocess isolation (09) | Fallback messaging; alternate backend |
| RISK-11 | Native decompiler plateau | H/M | Milestone gates M1–M8 (09, 18) | Adapters primary; native stays experimental |
| RISK-12 | Cross-view sync bugs | M/M | Single selection model (11) | Explicit sync actions as fallback |
| RISK-13 | Huge-graph rendering jank | M/M | Decimation/WebGL gating (12, 18) | Slice-based exploration |
| RISK-14 | Prompt injection via binary/tool text | M/H | Data labelling; tier gate; approval (13, 14) | Disable AI/MCP write tiers by policy |
| RISK-15 | AI hallucinated evidence | M/H | Citation validation layer (14) | Quarantine findings behind warning |
| RISK-16 | Sandbox escape via debugger/plugin | L/H | Least-privilege sessions; audits (15, 17) | Disable affected backend/platform |
| RISK-17 | Indicator false positives | H/M | Evidence+wording discipline (16) | Retire/retune rules with corpus data |
| RISK-18 | WASI/component churn | M/M | Pin runtime; `plugin-api` versioning (17) | Freeze guest ABI; delay host features |
| RISK-19 | Late performance debt | M/H | Baselines from PHASE-02; budgets PHASE-18 | Descope large-scale claims |
| RISK-20 | Signing/notarisation lead times | M/M | Start credential prep in PHASE-18 | Unsigned beta with clear warnings |
| RISK-21 | Evidence/support export leakage | M/H | Redaction, caps, explicit save (17, 20) | Keep export disabled; require review |
| RISK-22 | FFI memory/UB defects | M/H | §14 contracts, sanitizers, fuzz (01, 04) | Disable seam; fall back to Rust provider |
| RISK-23 | LLVM build/API churn cost exceeds value | M/H | Spike-gated adoption with exit criteria (01, 04) | Reject LLVM; keep incumbent providers |
| RISK-24 | Toolchain/MSRV drift breaks targets | M/M | Split pins recorded; matrix CI (02, 19) | Pin older deps; delay shell bumps |
| RISK-25 | C/C++ toolchain divergence per OS | M/H | One owner per artifact; native CI (04, 19) | Static-link or drop optional native module |

## 49. Dependency and Integration Matrix

Licence/status below is the adoption baseline for planning; PHASE-00/18 re-verifies each row against upstream before shipping. “Spike-gated” means no production dependency until the named evidence exists.

| Dependency | Role | Licence (baseline) | Platforms | Verdict |
|---|---|---|---|---|
| Rust std + serde/tokio/tracing ecosystem | Core platform | MIT/Apache-2.0 class (per-crate verify) | All | Adopt (already in use) |
| `object` | Unified object parsing | MIT OR Apache-2.0 | All | Adopt (in use) |
| `gimli` (+ addr2line-class) | DWARF | MIT OR Apache-2.0 | All | Adopt (in use) |
| `rusqlite` (bundled SQLite) | Persistence | MIT | All | Adopt (ADR-0004) |
| `iced-x86` | x86 decode | MIT | All | Adopt (in use) |
| Capstone (C library via Rust crate) | Multi-arch decode | BSD | All (C build per target) | Adopt stable line; differential-gated |
| LLVM (MC/Object) | Second-opinion decode/object | Apache-2.0 with LLVM exception | All (build-heavy) | Spike-gated (PHASE-01/04) |
| `cxx` | Rust↔C++ seam | MIT OR Apache-2.0 class (verify at pin) | All | Preferred for first-party C++ |
| `bindgen` / `cbindgen` | C header generation | BSD/MIT class (verify at pin) | Build-time | Confined use per §14 |
| CMake (for LLVM-class builds) | Native build orchestration | BSD-3-Clause | Build-time | Per-artifact ADR only |
| Tauri 2 + dialog plugin | Desktop shell | Apache-2.0 OR MIT | All desktop | Adopt (in use) |
| Lit + Vite + TypeScript | Embedded UI | BSD-3 / MIT class | Node 20 build | Adopt (in use) |
| CodeMirror 6 | Editor host | MIT | WebView | Adopt for viewers |
| Sigma/Graphology-class | Large-graph WebGL | MIT class (verify) | WebView | Benchmark-gated (PHASE-12) |
| MCP official spec + Rust SDK (`rmcp`) | MCP server | Spec/SDK licences verified at spike | All | Spike-gated (PHASE-13) |
| Wasmtime/WASI | Plugin guests | Apache-2.0 class (verify at pin) | All (component caveats) | PHASE-17, isolated |
| Ghidra (external) | Decompiler adapter | Apache-2.0 (upstream) | Java runtime | Optional user-installed adapter |
| Rizin (external) | Decompiler/CLI adapter | Licence per component — audit required | Native | Optional adapter; no redistribution assumption |
| GDB/LLDB/Frida (external) | Dynamic backends | Per-tool audit (Frida/GPL-class caution) | Per platform | Probe-gated adapters |
| NSIS / WiX Toolset | Windows installers | Per-tool licences (verify) | Windows | Adopt via Tauri bundler |

## 50. Technical Debt Strategy

- Debt is tracked as labelled issues with interest cost (which phase/task pays it). Temporary test doubles from contract-first work are deleted before their phase exit — audited in §47.
- Architecture tests (crate boundaries, IPC/MCP schema snapshots, FFI ABI version checks) prevent silent erosion; violations fail CI.
- A debt-sprint slot is reserved in every release train (PHASE-18/20); parser/IR/FFI schema migrations are preferred slow-down points (never rushed).
- No placeholder is presented as finished: experimental features are labelled in UI **and** capability matrices.
- Native seams carry explicit revisit dates: if a benchmark/licence/build-cost assumption expires, the ADR is reopened before the next release.

## 51. Maintenance Strategy

- Semantic versioning for the app; separate versioning for `plugin-api`, MCP wire contracts, IPC DTOs, IR schema, case-bundle schema, and FFI seam majors. Breaking schema changes require migration paths.
- Channels: nightly (unsigned, labelled) → beta (signed, opt-in) → stable (signed/notarised, updater policy-bound). Security fixes backport one minor train; EOL policy is published with each stable train.
- Support is best-effort via issue tracker + private vulnerability reporting; telemetry is opt-in diagnostics only (explicit, redacted support bundles — never automatic upload).
- Each release regenerates: SBOM, hashes, licence/advisory re-audit, capability-matrix diff, and release notes generated from merged changes + tier diffs (tier-honest).

## 52. Long-Term Engine Independence

RAVEL’s moat is its own normalised model: loaders, IR, lifters, graph, and (gradually) decompiler. External engines are accelerators and oracles, not foundations:

1. **Decoder independence:** Rust-native or thin-provider decoding for MVP architectures; LLVM/Capstone serve as differential oracles and coverage extenders.
2. **Decompiler independence:** native milestones M1–M8 earn promotion only through differential evidence; until then adapters carry production pseudocode.
3. **Format independence:** parsers owned in Rust over a unified model; external object libraries are replaceable components.
4. **Runtime independence:** Wasmtime guests and Python sidecars are sandboxed extensions; removing them cannot break project integrity.
5. **Exit drills:** per major train, verify RAVEL still opens/loads/disassembles/annotates with each optional backend disabled in turn. Failures are release blockers.

## 53. Research Backlog

Prioritised research (each item needs a spike with exit criteria before roadmap promotion): LLVM MC as second decoder (value vs build cost); `rmcp` adoption; Wasmtime component-model pinning; Frida/Windows-debug scope decisions; PDB/Breakpad ingestion depth; firmware filesystem coverage; semantic-similarity diffing; symbolic execution/emulation hooks; packer/unpacker research under safe dynamic analysis; WebGPU graph/editor rendering (benchmark-gated); full PDB types; managed IL→IR quality; ML-assisted firmware auto-base (always analyst-confirmed); multi-agent evals; collaborative projects (only after single-user excellence, with a new auth/threat-model ADR); remote MCP deployments (only with auth ADR).

## 54. Official References

Primary sources consulted for this baseline (re-verify at each phase gate; lockfiles remain the version truth):

- Tauri 2 distribution overview, Windows installer guide (NSIS/WiX, WebView2 modes, 32-bit/ARM targets), and macOS signing/notarization guide — https://v2.tauri.app/distribute/ · https://v2.tauri.app/distribute/windows-installer/ · https://v2.tauri.app/distribute/sign/macos/
- Model Context Protocol specification (2025-06-18): base protocol, capability negotiation, tools/resources/prompts, transports, security principles — https://modelcontextprotocol.io/specification/2025-06-18
- LLVM releases and licence (Apache-2.0 with LLVM exception) — https://llvm.org/releases/
- Capstone project (BSD licence, multi-arch framework; stable 5.0.x line, 6.x alpha tracked) — https://www.capstone-engine.org/
- CXX — safe Rust↔C++ interop (bridge model, shared-type regime) — https://cxx.rs/
- CMake buildsystem documentation (targets, imported targets, configurations) — https://cmake.org/cmake/help/latest/manual/cmake-buildsystem.7.html
- Rust, Cargo, `bindgen`/`cbindgen`, `cc` — official Rust ecosystem documentation (pin/verify versions at spike time).
- Microsoft WebView2 distribution concepts — https://learn.microsoft.com/microsoft-edge/webview2/
- Apple notarization and code-signing documentation — https://developer.apple.com/documentation/xcode
- NSIS and WiX Toolset documentation (installer generation via Tauri bundler) — https://nsis.sourceforge.io/ · https://wixtoolset.org/
- Ghidra, Rizin/radare2, Frida, GDB/LLDB upstream documentation (adapter feasibility; licences re-audited per PHASE-00/18).

*Final engineering philosophy: Rust owns the platform. C++ extends advanced native capabilities. C provides low-level interoperability. Tauri delivers the desktop runtime. Lit and TypeScript deliver the premium user experience. MCP connects RAVEL with the AI ecosystem. The analysis engine provides the evidence. The AI makes that evidence understandable.*

**RAVEL — Understand Beyond the Binary.**





