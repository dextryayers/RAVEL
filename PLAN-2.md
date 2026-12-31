# RAVEL PLAN-2: Real-Time Expert Reverse Engineering Workstation

## Advanced Analysis, Live Code, and Multi-Language Conversion Blueprint

- Status: Accepted as the post-foundation roadmap (builds on PLAN-1 PHASE-00..20 and PLAN-C-CPP NCC-00..15)
- Date: 2026-12-31
- Deepening pass: 2026-12-31 (file-level maps, sprint sequence, evidence templates, per-language deep dives, and acceptance checklists in sections 14-18)
- Companion documents: `PLAN-1.md` (parent blueprint), `PLAN-C-CPP.md` (native plan), `docs/roadmap-status.md` (live state), `docs/adr/` (decisions ADR-0001..0019)

### How to read this document

- PLAN-2 does not restart RAVEL. It takes the working foundation (52 workspace crates, Tauri 2 + Lit shell, native C/C++ kernels behind a C ABI, MCP server and Python sidecar client, Linux installers) and deepens it into a real-time, Ghidra-class workstation: analysis that starts from recognized entry points instead of blind linear sweeps, a right sidebar that shows live synchronized code for the current selection, and whole-program conversion of recovered functions into C, C++, Rust, Python, Go, and Ruby for reading.
- Phase IDs are `P2-00` through `P2-12`. Each phase states an objective, prerequisites, subphase tasks with the same table shape as PLAN-1 section 45, deliverable evidence artifacts, gates, risks, and an exit definition. A task without its evidence artifact is not done (PLAN-1 section 45.1 reading rule, unchanged).
- Evidence rules from PLAN-1 section 45.1 and PLAN-C-CPP section 7 remain normative: no fabricated metrics, versions, licences, coverage claims, or provider and GPU status; unverified upstream facts are fetched from primary sources or recorded as research tasks; budgets are ratified from measured medians, never invented in a plan document.

### ID conventions

| Prefix | Meaning |
|---|---|
| P2-00..P2-12 | PLAN-2 phases |
| TASK-P2-xx.yy | Atomic task inside a subphase |
| RA-INV-n | Real-time analysis invariant (numbered rules in section 4) |
| MCV-n | Multi-language conversion rule (numbered rules in section 6) |

### Current-state audit (evidence before promises)

Grounded in `docs/roadmap-status.md`, the ADR set, and a 2026-12-31 screenshot of a real analyst project (`tes` at `/home/aniipid/Project/RV`, x86 image, Assembly tab active, inspector showing RVA `0x4020`).

What already exists and is verified by tests in this repo:

- Formats and loading: ELF, PE, Mach-O, raw, firmware, managed and WASM crates; hash-addressed project storage with integrity checks; bounded import with magic detection and archive expansion.
- Disassembly: iced-x86 production decoder with Capstone as dev-only differential oracle (ADR-0016); recursive and linear modes; bounded windows with explicit truncation flags; function candidates from recursive traversal.
- IR and analysis: lifter to a shared IR, CFG with dominators and natural loops, dataflow and type/signature hypothesis crates, structural fingerprinting and diff with relocation-invariant matching.
- Decompiler: first-party experimental native path M1-M5 (regions, constant folding with width masking, variable hypotheses, conservative type and signature hypotheses) emitting C-like pseudocode text with source maps and diagnostics. Labeled experimental everywhere it appears.
- Native kernels (real `.c`/`.cpp` files, `cc` builds, hidden visibility, ASan/UBSan option): C CRC32, Adler-32, FNV-1a64, histogram, ASCII/UTF-16LE string scan; C++ BMH find-all with runtime AVX2 dispatch, Aho-Corasick, windowed entropy, structural fingerprint, constant folding, CSR graph build with bitset dominators and BFS levels, Linux ptrace helper behind consent. Production adoption so far: pattern search and Aho-Corasick in signature packs, fingerprint hash prefilter in diff (both with automatic Rust fallbacks and identical semantics).
- Automation: embedded MCP server (protocol `2025-06-18`, 8 tools: `project.current`, `project.list_images`, `image.detail`, `image.bytes_window`, `image.disassemble`, `binary.diff`, `binary.indicators`, `project.import_binary`) and a stdlib Python sidecar client with parity helpers and tests.
- AI: investigator panel prepares bounded evidence context for an analyst question through `ai_prepare_binary`; it never calls a provider and quarantines hallucinated evidence ids. Provider adapters exist; native inference engines (ONNX Runtime, llama.cpp) researched and deferred in ADR-0018.
- Desktop: Tauri 2 shell on Rust 1.97 (workspace MSRV 1.85), Lit panels in a dock layout with draggable splitters, command palette, live project flow (three import methods, three language-independent paths into Assembly), central Settings tab, Linux `.deb`/`.rpm` installers built and launch-smoke-tested locally; Windows/macOS installers via the native-runner release workflow (unsigned until certificates exist, ADR-0019).
- Quality gates: boundary checker (53 manifests), native SBOM completeness checker, nightly libFuzzer campaign over the C/C++ kernels (ASan/UBSan, regression seeds kept), seeded fuzz smoke in the normal test suite, sanitizer CI job, support-bundle seeded-secret drill.

Screenshot findings that motivate PLAN-2 (each is a numbered defect or gap, addressed by a named phase):

| ID | Finding | Addressed by |
|---|---|---|
| F1 | Assembly shows a linear sweep through an unverified region: 1-2 byte `add`/`xor` noise with `[high]` confidence on every row. Confidence is per-decode, not per-region, and the UI looks authoritative while showing garbage. | P2-01 |
| F2 | The window starts mid-region with no function boundary context: no entry marker, no function name range, no way to tell code from data. | P2-01, P2-02 |
| F3 | Right sidebar still shows "Types / annotations: not available from current selection contract" even though the backend produces type and signature hypotheses. The selection contract stops at the RVA string. | P2-03, P2-05 |
| F4 | Session log is flooded with `workspace.layout.save` OK lines (full layout JSON, fractional `bottomHeight` like `182.302734375`). At 200 lines the cap evicts real analysis history within a minute of resizing. | P2-00 |
| F5 | No live code beside the assembly: pseudocode lives only in its own tab, so reading assembly and code side by side means tab switching, exactly what Ghidra's synchronized listings avoid. | P2-05 |
| F6 | No way to read recovered logic in another language. Whole-program reading in Python, Rust, Go, or Ruby is impossible today. | P2-04, P2-08 |

## 1. Executive summary

PLAN-1 built a correct, bounded, honest workstation. PLAN-2 makes it expert and real-time:

1. Analysis starts from evidence (entry points, symbols, call chains, entropy-classified regions) and says so. Linear sweep becomes an explicit analyst-requested mode over a labeled region, never the silent default over unknown bytes.
2. Selection is the single source of truth. Assembly, pseudocode, hex, graph, the AI investigator, and the right sidebar Live Code view all follow the same RVA and function, with forward/back navigation history.
3. Recovered functions convert to six target languages (C, C++, Rust, Python, Go, Ruby) as structural renderings of the same pseudocode IR text, ordered callees-first over the call graph, deduplicated by content fingerprint, and labeled experimental with their diagnostics attached.
4. The pipeline is streaming: disassembly, lifting, and decompilation report progress, support cancellation, and publish partial results with explicit coverage instead of freezing the UI or fabricating completeness.
5. Every layer gets deeper tests where it is weakest: decoder differential corpus widening, converter round-trip sanity checks, a fuzz target for the converter input, and screenshot regression checks per view.

## 2. Product vision and philosophy additions

PLAN-1 section 3 philosophy stands. PLAN-2 adds four operating principles:

- **Entry-point first.** Bytes are code only when evidence says so (entry header, symbol, call target, or analyst declaration). Everything else is data until promoted by analysis or the analyst. Confidence labels describe decode certainty, and region labels describe code-versus-data certainty. The two are never merged into one badge.
- **Live synchronization.** One selection drives every view. Moving in Assembly moves Hex, Graph, Pseudocode, AI context, and Live Code in the same frame. No view keeps a stale private cursor.
- **Conversion is rendering, not recompilation.** Target-language output is a structural rendering of recovered pseudocode for reading. It carries the same diagnostics, unknowns, and experimental label as the source pseudocode. It must never be presented as compilable reconstruction of the original program.
- **Whole program, bounded honestly.** Converting "the whole software" means every known function candidate up to an explicit cap, ordered and deduplicated, with the uncovered remainder counted and named. Caps are part of the output header, not hidden.

## 3. Goals, non-goals, and honesty tiers

### 3.1 Goals

- G1: Recursive-first analysis with region classification (code, data, unknown) visible in Assembly, Hex, and Graph.
- G2: Selection contract v2 carrying function identity, types, signature hypothesis, comments, and xrefs to every view and the sidebar.
- G3: Live Code sidebar with six-language conversion for the selected function, plus bounded whole-program conversion.
- P2-04/P2-08: Conversion reachable from the desktop UI, MCP (two Analysis-tier tools), and the Python client with identical semantics.
- G5: Streaming analysis jobs with progress, cancellation, and partial-result publishing through the existing task scheduler and session log.
- G6: Navigation history (back/forward), go-to-address, and synchronized cursors across views.
- G7: Virtualized large listings so multi-megabyte binaries stay fluid; budgets ratified from measured baselines per P2-09.
- G8: Screenshot regression coverage per primary view in CI (names, layout invariants, absence of status-chip slop), extending the current build and store-contract gates.

### 3.2 Non-goals

- No general-purpose recompiler and no claim that converted code rebuilds the original binary.
- No new disassembler adoption; iced-x86 stays production, Capstone stays the dev oracle (ADR-0016 stands).
- No GPU backend adoption in PLAN-2 unless the ADR-0019 revisit trigger fires (workspace MSRV decision or a measured workload win). CPU SIMD and the existing Rust/C/C++ kernels remain the reference truth.
- No native AI inference adoption; ADR-0018 deferral stands until a named task with model provenance and eval evidence exists.
- No markup, gradient, glow, or badge-driven visual language. The graphite and amber token system and the no-em-dash product-copy rule from the UI part 2 pass remain normative.

### 3.3 Honesty tiers (extends PLAN-1 section 4.2)

| Tier | Meaning in PLAN-2 | Example |
|---|---|---|
| Verified | Measured or tested in this repo, artifact attached | Recursive candidates for a fixture binary with differential agreement ratio |
| Derived | Computed from verified facts by a tested rule | Region label from section kind plus entropy band |
| Hypothesized | Conservative inference, shown with diagnostics | Type and signature hypotheses (existing M4/M5) |
| Experimental | Best-effort rendering with known limits stated | Multi-language conversion output |
| Unavailable | Probe or service cannot answer; said plainly | Provider state in the AI panel today |

## 4. Real-time analysis invariants

- RA-INV-1: A byte range is shown as instructions only under a named region label (entry-point code, function candidate, analyst-declared code, or explicit linear sweep). The label is part of the row header, not a footnote.
- RA-INV-2: Decode confidence and region certainty are separate columns. `[high]` decode confidence on data bytes must never again be the only signal on screen.
- RA-INV-3: Every analysis job publishes coverage: bytes decoded, functions found, unresolved indirect targets, truncated windows. Partial results are labeled partial in the view that shows them.
- RA-INV-4: Selection is one value (`{image_id, rva}` plus optional function id) consumed by all views. Views never invent their own cursor position.
- RA-INV-5: Long-running work runs on scheduler threads with progress events and cooperative cancellation. The WebView thread never blocks on disassembly, lifting, or conversion.
- RA-INV-6: Layout and view state saves are coalesced (save on drag end or debounce) and never logged at OK level with payload dumps. Session log entries stay one line, human-readable.
- RA-INV-7: Panel dimensions are integers. Splitter math rounds at the store boundary.

## 5. Target pipeline architecture

```text
import (magic, archive expansion, hashes)
  -> image registry (sections, symbols, entry points, entropy windows)
  -> region classification (section kind x entropy band x analyst marks)
  -> recursive disassembly from proven entries (decoders per arch)
  -> linear sweep only on analyst request, inside a labeled region
  -> lift to IR (per arch) -> CFG, dominators, loops
  -> dataflow, variable recovery, type and signature hypotheses
  -> decompiler-native M6+ (structured regions, simplified expressions)
  -> pseudocode text + source map + diagnostics (single source of truth)
  -> multi-language renderer (C, C++, Rust, Python, Go, Ruby)
  -> call-graph ordering (native BFS levels) + body dedupe (native FNV-1a)
  -> app-services DTOs -> Tauri IPC + MCP tools + Python client
  -> synchronized views: Assembly, Pseudocode, Live Code sidebar, Hex, Graph, AI
```

Ownership stays as ADR-0013/0015 fixed it: Rust owns control plane, persistence, authorization, and orchestration; C++ owns heavyweight graph and pattern kernels; C owns byte primitives. PLAN-2 adds no new cross-language seam. The converter is a pure Rust text transformation over pseudocode the backend already produced; the two native kernels it newly exercises (BFS levels in `ravel_graph.cpp`, FNV-1a64 in `ravel_checksums.c`) are already behind the v1 ABI.

## 6. Multi-language conversion rules

- MCV-1: Input is the exact pseudocode text plus diagnostics from `decompile_native`. The converter never re-lifts assembly and never invents statements.
- MCV-2: Output header states target language, entry RVA, experimental status, function name, and every source diagnostic that is not a pure style note.
- MCV-3: Function framing per language: C and C++ braces with `void` hypothesis signature, Rust `fn` with `let mut` introduced on first assignment, Python `def` with 4-space indent, Go `func` with `:=` introduction, Ruby `def`/`end`.
- MCV-4: Calls lose the pseudocode `call` keyword in every target. Indirect calls render through a `deref`-style placeholder only where the target has no pointer-call syntax, and the placeholder is named in the header.
- MCV-5: Dereference and store render idiomatically where the target supports it (C, C++, Go, Rust inside `unsafe` blocks at function scope) and through named helpers (`deref()`, `store()`) in Python and Ruby, listed in the header.
- MCV-6: Unstructured branches (`goto`, `if (cond) goto`) render as real gotos only in C, C++, and Go after block labels are emitted for every referenced block. In Rust, Python, and Ruby they render as structured comments (`# goto block_N` style per target) so output stays syntactically plausible and never pretends control flow was recovered.
- MCV-7: Constants, registers-turned-variables, and block comments keep pseudocode names. No renaming, no type invention beyond the M4/M5 hypotheses already present.
- MCV-8: Whole-program conversion orders functions callees-first using BFS levels from the entry candidate over the extracted call graph, deduplicates byte-identical bodies by FNV-1a64 fingerprint with a `duplicate of <name> omitted` comment, caps at a caller-visible maximum (default 64 functions), and appends a coverage footer listing converted, deduplicated, and remaining counts.
- MCV-9: Every converter output passes sanity checks before delivery: balanced delimiters per target rules, no empty body for a non-empty input, line count within a stated factor of the source. Failures return a typed error, never partial text dressed as success.
- MCV-10: Conversion is Analysis-tier in MCP authorization. It executes nothing and writes nothing.

## 7. Phases

### P2-00: Baseline fixes and regression harness

- Objective/rationale: Fix the visible defects F4 and the fractional-dimension bug first, and give every later phase a way to prove it did not regress the windows that already work.
- Prerequisites: current mainline. Design/decisions: log policy and rounding live in the stores, not the panels.

| Subphase | Tasks |
|---|---|
| 00.01 Log hygiene | TASK-P2-00.001 Layout saves log only failures (one line, no JSON payload) · TASK-P2-00.002 Dimension setters round to integers at the store boundary (widths and bottom height) · TASK-P2-00.003 Extension of store contract tests for rounding and save coalescing |
| 00.02 Screenshot harness | TASK-P2-00.004 Headless launch script producing named PNGs per primary view (overview, assembly on fixture, settings, AI) · TASK-P2-00.005 Artifact checks in CI: non-blank render, expected landmark strings present, no status-chip text in topbar |

- Deliverables: quiet session log during resizing, integer layout persistence, screenshot artifacts attached to CI runs.
- Evidence: store tests green; harness PNGs committed as CI artifacts with the workflow run id; before/after log excerpt in the PR.
- Gate: resizing any splitter for 10 seconds produces zero OK layout-save lines.
- Risks: screenshot flakiness on shared runners (mitigate with the virtual display already used locally and retry-once policy).
- Exit: F4 closed with evidence; harness available for P2-05 and P2-10.

### P2-01: Analysis pipeline v2: entries first, regions labeled

- Objective/rationale: Replace blind linear windows with evidence-led traversal and make code-versus-data status impossible to miss (F1, F2).
- Prerequisites: P2-00. Design/decisions: region classification combines section kind, entropy band (existing C++ kernel thresholds 5.5 and 7.2), and analyst marks; recursive traversal stays the default analysis mode.

| Subphase | Tasks |
|---|---|
| 01.01 Region model | TASK-P2-01.001 Region DTO (kind code/data/unknown, source of classification, RVA range) in shared-types and image detail · TASK-P2-01.002 Classification rules with unit tests per format fixture · TASK-P2-01.003 Analyst region marks persisted per project (force code/data) |
| 01.02 Traversal quality | TASK-P2-01.004 Entry set assembly (headers, symbols, TLS callbacks where parsed, analyst marks) feeding recursive disassembly · TASK-P2-01.005 Linear sweep demoted to explicit analyst action scoped to one labeled region · TASK-P2-01.006 Decode-confidence versus region-certainty split in DTO and Assembly columns |
| 01.03 Window UX | TASK-P2-01.007 Function-boundary header in Assembly (entry, end, candidate provenance) · TASK-P2-01.008 Paging controls for bounded windows with coverage text (decoded/total, truncated flags) · TASK-P2-01.009 Go-to-entry and go-to-address actions |

- Deliverables: region labels in Assembly, Hex, and Graph; recursive-first defaults; analyst marks persisted.
- Evidence: fixture binaries (PE, ELF, raw) with expected region maps asserted in tests; differential decode agreement report per arch (existing oracle harness, widened corpus in P2-11).
- Gate: on the raw and PE fixtures, no data-classified region renders as instructions without an explicit analyst sweep action.
- Risks: entry-less raw firmware has no proven entries (fallback is analyst-declared code ranges, labeled as such; never silent sweep).
- Exit: F1 and F2 closed on fixtures; screenshot of the same project class as the motivating screenshot shows boundary headers and region labels.

### P2-02: Program knowledge: functions, xrefs, annotations

- Objective/rationale: Give every view a shared, queryable program graph instead of per-view guesses.
- Prerequisites: P2-01.

| Subphase | Tasks |
|---|---|
| 02.01 Function store | TASK-P2-02.001 Persisted function records (entry, end, name, provenance, confidence) per image · TASK-P2-02.002 Analyst rename and comment annotations with tombstones and export in case bundles |
| 02.02 Xrefs | TASK-P2-02.003 Code, data, and string cross-references computed during analysis (bounded, paged) · TASK-P2-02.004 Xref lists in inspector and Assembly go-to-definition targets |
| 02.03 Call graph | TASK-P2-02.005 Call graph edges from direct calls today, indirect edges marked unresolved with counts · TASK-P2-02.006 Graph view modes: CFG per function (existing) and call graph per image |

- Deliverables: function list with names, working xrefs, call graph view.
- Evidence: fixture assertions for known call chains; annotation round-trip through case bundle export/import.
- Gate: renaming a function in Assembly updates Pseudocode, Live Code, and Graph labels in the same frame.
- Risks: indirect-call resolution temptation (stay honest: unresolved stays unresolved, P2-01 RA-INV-3).

### P2-03: Decompiler maturation M6-M8 and the selection contract

- Objective/rationale: Close F3 by wiring what the lifter already knows (types, signature, variables) through a typed selection contract, and deepen structured output.
- Prerequisites: P2-02 function records.

| Subphase | Tasks |
|---|---|
| 03.01 Selection contract v2 | TASK-P2-03.001 Selection DTO gains function_id, function name, type hypotheses, signature hypothesis, comments, xref counts · TASK-P2-03.002 Inspector renders contract fields or explicit unavailable reasons per field (never a blanket unavailable) |
| 03.02 Structured regions | TASK-P2-03.003 If/else and loop rendering from M1 regions in pseudocode text (still experimental) · TASK-P2-03.004 Variable recovery display (names, storage widths) in Pseudocode and Live Code |
| 03.03 Diagnostics surface | TASK-P2-03.005 Per-function diagnostics list in Pseudocode header (side effects, unsupported ops, hypotheses) · TASK-P2-03.006 Quality report mapping to UI counters (regions, simplified, variables) |

- Deliverables: inspector fully populated from contract v2; structured pseudocode v2.
- Evidence: DTO contract tests; golden pseudocode texts for fixtures reviewed in PR; diagnostics visible in screenshot.
- Gate: selecting any candidate function shows either real type data or a per-field unavailable reason; the blanket string from F3 is gone.
- Risks: hypothesis display mistaken for ground truth (label every hypothesis block, keep experimental flags).

### P2-04: Multi-language conversion engine (Rust core, native ordering)

- Objective/rationale: Implement MCV-1..MCV-10 in the decompiler crate and prove structure with tests before any UI exposes it.
- Prerequisites: P2-03 pseudocode v2 text shape frozen for fixtures.

| Subphase | Tasks |
|---|---|
| 04.01 Single-function renderer | TASK-P2-04.001 `TargetLanguage` enum (C, Cpp, Rust, Python, Go, Ruby) with parse and id rules · TASK-P2-04.002 Line classifier and per-language renderers per MCV-3..MCV-7 · TASK-P2-04.003 Sanity checker per MCV-9 (delimiter balance, non-empty body, line factor) |
| 04.02 Whole-program assembly | TASK-P2-04.004 Call-graph extraction from pseudocode texts (`sub_<hex>` call sites) · TASK-P2-04.005 Callees-first ordering via native BFS levels (`ravel_probe_bfs_levels`) · TASK-P2-04.006 Body dedupe via native FNV-1a64 (`ravel_probe_fnv1a64`) with duplicate comments |
| 04.03 Tests | TASK-P2-04.007 Golden tests per language on one representative function (assign, load, store, call, branch, return, side effect) · TASK-P2-04.008 Adversarial inputs: empty text, unknown lines preserved as comments, deep nesting caps |

- Deliverables: `convert_pseudocode` and `convert_whole_program` in decompiler-native; app-services DTOs `ConvertedCodeDto` and `ConvertedProgramDto`.
- Evidence: golden files per language in repo; test output showing MCV-9 checks on every golden.
- Gate: all six goldens reviewed in PR; unknown pseudocode lines survive as comments in every target (nothing silently dropped).
- Risks: target syntax drift (renderings are reading aids; goldens pin current behavior deliberately).

### P2-05: Live Code sidebar and synchronized views

- Objective/rationale: The right sidebar becomes the real-time code surface (F5): selection changes re-render code beside the assembly, in the chosen language, without tab switching.
- Prerequisites: P2-03 contract, P2-04 renderer.

| Subphase | Tasks |
|---|---|
| 05.01 Live Code section | TASK-P2-05.001 Sidebar top section: function name, entry RVA, language segmented control (C, C++, Rust, Python, Go, Ruby) · TASK-P2-05.002 Auto-load on selection or image change with debounce and cancellation of stale loads · TASK-P2-05.003 Loading, error, and unknown-entry states with typed messages · TASK-P2-05.004 Copy code and Convert whole program actions with progress and coverage footer |
| 05.02 Synchronization | TASK-P2-05.005 Assembly, Pseudocode, Hex, Graph, and AI consume selection contract v2 · TASK-P2-05.006 Navigation history (back/forward) and go-to-address dialog · TASK-P2-05.007 Sidebar collapses to Selection-only when no image is loaded (no placeholder code) |
| 05.03 Inspector completion | TASK-P2-05.008 Types and annotations from contract v2 replace the F3 blanket unavailable · TASK-P2-05.009 Xrefs and comments sections with bounded lists |

- Deliverables: live synchronized code in the sidebar; history navigation.
- Evidence: screenshot sequence (assembly selection change visibly updates sidebar code) attached to the milestone PR; store contract tests for selection propagation.
- Gate: clicking three different instructions in three functions updates Live Code three times with matching entry RVAs, no stale cache showing a previous function.
- Risks: request storms on rapid selection changes (debounce 120 ms and generation counters per load).

### P2-06: Streaming analysis jobs

- Objective/rationale: Turn one-shot analysis calls into scheduled, cancellable jobs with progress, per RA-INV-5.
- Prerequisites: P2-01 pipeline; task-scheduler crate exists.

| Subphase | Tasks |
|---|---|
| 06.01 Job model | TASK-P2-06.001 Analysis job DTO (run id, phase, percent, cancellable flag) extending AnalysisStatusDto usage · TASK-P2-06.002 Progress events through the existing event system into the session log (rate-limited, one line per phase change) |
| 06.02 Cancellation | TASK-P2-06.003 Cooperative cancellation tokens in disassembly, lifting, and conversion loops · TASK-P2-06.004 Partial results published with coverage on cancel, labeled partial |
| 06.03 UI surface | TASK-P2-06.005 Job progress in console panel with cancel buttons · TASK-P2-06.006 Assembly Run analysis becomes a job with determinate progress stages |

- Deliverables: cancellable analysis with honest partial states.
- Evidence: cancellation test on a large fixture (job stops, partial flagged, UI responsive measured by screenshot harness timing).
- Gate: cancelling a running job returns control in under one second on the reference fixture; no orphan scheduler threads (test asserts thread cleanup).

### P2-07: Native kernels: adoption round two (C and C++)

- Objective/rationale: Adopt the remaining proven kernels where release benchmarks showed parity or better, and keep the ones that lost behind their measured-worse verdicts. No new ABI surface without a P2-04-style consumer.
- Prerequisites: NCC-13 baseline JSON; convert-all call graph extraction from P2-04.

| Subphase | Tasks |
|---|---|
| 07.01 Graph kernel adoption | TASK-P2-07.001 Call-graph ordering in whole-program conversion via `ravel_probe_bfs_levels` (C++) · TASK-P2-07.002 Dominator use in region structuring where release profile shows wins |
| 07.02 Byte kernel adoption | TASK-P2-07.003 FNV-1a64 dedupe in conversion (C, `ravel_checksums.c`) · TASK-P2-07.004 String scan on the intelligence corpus path if re-benchmark confirms the earlier win at production sizes |
| 07.03 Rejected adoptions stay rejected | TASK-P2-07.005 Entropy, histogram, constant folding remain Rust-side until zero-copy columnar IR input exists; verdicts re-measured and recorded in a new baseline JSON |

- Deliverables: conversion ordering and dedupe in production paths; refreshed baseline JSON with per-kernel verdicts.
- Evidence: release-profile bench runs appended to `benchmarks/results/` with toolchain and corpus version.
- Gate: every adopted kernel has a same-semantics fallback when the native call fails validation, proven by a fault-injection test.

### P2-08: MCP tools and Python automation for conversion

- Objective/rationale: Make conversion addressable by agents and scripts with the same honesty rules as the UI.
- Prerequisites: P2-04 DTOs.

| Subphase | Tasks |
|---|---|
| 08.01 MCP surface | TASK-P2-08.001 `image.convert_code` tool (Analysis tier): image_id, entry_rva, language enum · TASK-P2-08.002 `image.convert_all` tool (Analysis tier): image_id, language, max_functions with coverage footer · TASK-P2-08.003 inputSchema discipline and error shapes matching existing tools |
| 08.02 Python client | TASK-P2-08.004 `convert_code` and `convert_all` helpers in `python/ravel_client.py` with domain validation · TASK-P2-08.005 Unit tests over the stub transport plus env-gated live smoke (existing pattern) · TASK-P2-08.006 Cookbook example converting a fixture binary to Python and Rust |
| 08.03 AI investigator link | TASK-P2-08.007 Investigator context gains an optional converted-code section for the target function, bounded by the same byte budget |

- Deliverables: 10 MCP tools total; Python parity for conversion; cookbook in repo.
- Evidence: MCP contract tests (tool list, schema, denial tiers); Python test suite green locally and in CI step.
- Gate: a Python script converts a fixture function to Rust with no desktop UI involved, output byte-identical to the UI path for the same input (shared Rust renderer).

### P2-09: Performance and scale hardening

- Objective/rationale: Keep multi-megabyte binaries fluid in every view; ratify budgets from measurements, per PLAN-1 section 33.1 workflow.
- Prerequisites: P2-06 jobs (progress makes costs visible), P2-00 harness.

| Subphase | Tasks |
|---|---|
| 09.01 Virtualized listings | TASK-P2-09.001 Assembly and pseudocode lists render bounded windows with spacer-based virtualization past 2,000 rows · TASK-P2-09.002 Hex view window paging already bounded; add seek by RVA with the same controls as Assembly |
| 09.02 Budgets | TASK-P2-09.003 Baseline JSON per profile (cold start, import, disassemble 10 MB fixture, convert-all 64 functions) from median-of-three runs · TASK-P2-09.004 Budget ratification PR with thresholds derived from those medians, then CI medians tracked as warnings before becoming gates |
| 09.03 Hot paths | TASK-P2-09.005 Profile-driven fixes only (allocator, copying, or IPC payload cuts) each with before/after bench links |

- Deliverables: virtualized views; ratified budget set in CI.
- Evidence: bench JSONs with toolchain, profile, fixture versions; screenshot at 100k instructions showing smooth scroll region.
- Gate: no view renders more than its window cap of DOM rows; budgets either green or explicitly waived in the ratification PR (never silently red).

### P2-10: UI/UX expert pass

- Objective/rationale: Finish the workspace as a coherent expert surface: every panel resizable, collapsible where long, keyboard complete, and free of placeholder states that look like features.
- Prerequisites: P2-05 sidebar, P2-00 screenshot harness.

| Subphase | Tasks |
|---|---|
| 10.01 Panel system | TASK-P2-10.001 All primary panels honor splitter resizing already shipped for explorer/inspector/console; add collapse-all and layout presets persistence (extending Settings presets) · TASK-P2-10.002 Empty, loading, error, and truncated states audited per panel against one pattern language |
| 10.02 Keyboard map | TASK-P2-10.003 Back/forward, go-to-address, tab close/reopen, and Live Code language switching on the keyboard · TASK-P2-10.004 Help dialog generated from the same table the handlers use (no stale rows) |
| 10.03 Visual regression | TASK-P2-10.005 Screenshot set per view in CI artifacts (overview, assembly, pseudocode tab, live sidebar, graph, hex, AI, settings, release) · TASK-P2-10.006 Landmark assertions: no status chips in topbar, no em dash in product copy, no gradient backgrounds |

- Deliverables: complete keyboard map, audited states, screenshot regression set.
- Evidence: CI screenshot artifacts per release candidate; grep gates in CI for forbidden patterns (gradients, em dash in `frontend/src` product strings).
- Gate: every primary view has a current screenshot artifact; a fresh analyst can reach every PLAN-2 feature by keyboard alone.

### P2-11: Security, correctness, and differential campaigns

- Objective/rationale: Deepen proof where PLAN-2 adds surface: converter input is now attacker-influencable text, and traversal quality is a correctness claim.
- Prerequisites: P2-04 converter, nightly fuzz workflow exists.

| Subphase | Tasks |
|---|---|
| 11.01 Fuzzing | TASK-P2-11.001 libFuzzer target for the pseudocode-to-target converter (malformed lines, huge inputs, delimiter floods) in the nightly campaign · TASK-P2-11.002 Seeded smoke extension for region classification inputs |
| 11.02 Differential corpus | TASK-P2-11.003 Widen decoder differential fixtures per arch and format with agreement ratios published per release · TASK-P2-11.004 Converter golden corpus grows with each fixture function added |
| 11.03 Supply chain | TASK-P2-11.005 SBOM checker extended to any new native source files from P2-07 · TASK-P2-11.006 Dependency and licence re-audit for the release train (cargo-deny already gates) |

- Deliverables: converter fuzz target in nightly; widened differential report.
- Evidence: fuzz run artifacts with corpus regression seeds; differential JSON with ratios per arch.
- Gate: converter fuzz clean for the campaign duration; any crash becomes a regression seed before the fix ships (existing nightly discipline).

### P2-12: Packaging, distribution, and release readiness

- Objective/rationale: Ship PLAN-2 as installable artifacts with the same traceability PLAN-1 section 46 demands.
- Prerequisites: P2-10 screenshot set, P2-11 campaigns.

| Subphase | Tasks |
|---|---|
| 12.01 Native-runner builds | TASK-P2-12.001 Release workflow run producing `.deb`/`.rpm`/AppImage, NSIS/MSI, and app/dmg from the same commit · TASK-P2-12.002 Per-artifact SHA256SUMS and SBOM publication |
| 12.02 Install matrix | TASK-P2-12.003 Clean-runner install, launch, import fixture, convert, uninstall transcript per claimed target · TASK-P2-12.004 Unsigned-artifact warnings documented in release notes until certificates exist (ADR-0019) |
| 12.03 Release record | TASK-P2-12.005 Release notes generated from the matrix diff (tiers match evidence, zero untested-target claims) · TASK-P2-12.006 Rollback rehearsal from the retained previous artifact |

- Deliverables: signed-or-clearly-unsigned installers per claimed target with transcripts.
- Evidence: workflow artifacts, matrix transcripts, checksums, release record in repo.
- Gate: any red matrix row removes that target from the supported list for this release.

## 8. Workstreams by language

| Language | PLAN-2 ownership |
|---|---|
| Rust | Region model and traversal (app-services, disassembler, analysis crates), function/xref store (project-store), decompiler structured regions and converter (decompiler-native), DTOs (app-services), MCP tools (mcp-server), shell commands (tauri-app), job plumbing (task-scheduler, event-system) |
| C++ | Graph ordering for whole-program conversion (`ravel_graph.cpp` BFS levels, dominators where re-benchmarked), existing search kernels unchanged in ABI |
| C | FNV-1a64 body fingerprinting for dedupe (`ravel_checksums.c`), existing byte primitives unchanged in ABI |
| Python | Sidecar client conversion helpers, stub-transport tests, live smoke, cookbook conversion example (`python/`) |
| TypeScript | Live Code sidebar, synchronized selection and history, virtualized listings, import tiles and tiles-adjacent flows, settings presets, keyboard map, screenshot harness client side (`frontend/src`) |

ABI rule: PLAN-2 adds no new native symbols. If a future phase proves a kernel gap with bench evidence, it follows ADR-0019 versioning (additive symbols, wrapper mismatch rejection) and gets its own spike ADR first.

## 9. Atomic decomposition annex

| Subphase | Atomic tasks | Evidence artifact | Gate |
|---|---|---|---|
| 00.01 | Layout-save log policy · integer dimensions in store setters · contract tests | Test output + before/after session log excerpt | Zero OK save lines while resizing |
| 00.02 | Headless screenshot script · CI artifact upload · landmark assertions | PNG set per run | Harness green on two consecutive runs |
| 01.01 | Region DTO and rules · analyst marks persistence | Fixture region assertions | Data regions never render as code by default |
| 01.02 | Entry set assembly · sweep demotion · dual certainty columns | Differential report | Traversal starts only from proven entries |
| 01.03 | Boundary headers · paging · go-to actions | Screenshot of fixture project | Function context visible without scrolling |
| 02.01 | Function records store · rename/comment annotations | Round-trip test via case bundle | Rename propagates same-frame |
| 02.02 | Bounded xref computation · inspector lists | Fixture xref assertions | Xref counts match fixture ground truth |
| 02.03 | Call graph edges and view mode | Graph screenshot | Unresolved indirect edges counted, not hidden |
| 03.01 | Selection contract v2 · inspector field rendering | Contract tests | No blanket unavailable string remains |
| 03.02 | Structured if/loop rendering · variable display | Golden pseudocode review | Goldens reviewed and pinned |
| 03.03 | Diagnostics surface · quality counters | Screenshot with diagnostics visible | Every hypothesis labeled |
| 04.01 | TargetLanguage enum · renderers · MCV-9 sanity checker | Six golden tests | Unknown lines preserved as comments |
| 04.02 | Call extraction · BFS ordering · FNV dedupe | Convert-all golden with footer counts | Callees precede callers; duplicates commented |
| 04.03 | Adversarial converter tests | Fuzz-ready unit suite | Caps and errors typed, never panics |
| 05.01 | Live Code section · debounce loads · copy/convert-all | Screenshot sequence | No stale function after rapid selection changes |
| 05.02 | Selection sync · history · go-to-address | Contract tests + screenshot | All views share one cursor |
| 05.03 | Inspector types, xrefs, comments | Screenshot | F3 closed visually |
| 06.01 | Job DTO and progress events | Job lifecycle test | Progress reaches console per phase |
| 06.02 | Cancellation tokens · partial publishing | Cancel test on large fixture | Control back under 1 s, partial labeled |
| 06.03 | Console job UI · Assembly job wiring | Screenshot | Cancel button works mid-run |
| 07.01 | BFS ordering in production conversion | Bench JSON | Fallback proven by fault injection |
| 07.02 | FNV dedupe · string-scan re-benchmark | Bench JSON | Identical output with and without native |
| 07.03 | Rejected-kernel verdicts refreshed | Baseline JSON | No adoption without measured win |
| 08.01 | Two MCP conversion tools · schemas · tiers | MCP contract tests | Denials and errors match existing tools |
| 08.02 | Python helpers · tests · cookbook | Python suite green | UI and Python outputs byte-identical |
| 08.03 | Investigator context gains converted code | Budget assertion test | Byte budget never exceeded |
| 09.01 | Virtualized assembly/pseudocode listings | Row-count assertion test | DOM rows bounded at any dataset size |
| 09.02 | Baseline JSONs · budget ratification | Median reports | Thresholds derived, not invented |
| 09.03 | Profile-driven hot-path fixes | Before/after benches | Each fix links its measurement |
| 10.01 | Panel resize/collapse audit · state patterns | Screenshot set | Every panel resizable or explicitly fixed |
| 10.02 | Keyboard completion · generated help | Help dialog screenshot | Every feature keyboard-reachable |
| 10.03 | CI screenshot regression · pattern greps | CI artifacts | Forbidden patterns fail the build |
| 11.01 | Converter fuzz target · seeded classification smoke | Nightly artifacts | Clean campaign or seeds added |
| 11.02 | Differential corpus widening · ratio report | Differential JSON | Ratios published per arch |
| 11.03 | SBOM extension · licence re-audit | Checker output | No unlisted native sources |
| 12.01 | Native-runner artifact builds | Workflow artifacts | All claimed formats present |
| 12.02 | Install/launch/import/convert/uninstall transcripts | Matrix transcripts | Red row removes the target claim |
| 12.03 | Release notes from matrix · rollback rehearsal | Release record | Notes match evidence exactly |

## 10. Budget and measurement workflow

- Every phase touching startup, import, disassembly, lifting, conversion, rendering, or IPC attaches a baseline JSON under `benchmarks/results/` naming toolchain, profile, fixture corpus version, and harness command, following the existing `native-kernel-baseline` precedent.
- Budgets are provisional warnings until P2-09 ratifies them from median-of-three runs on the three reference profiles. A feature that cannot name its cost (bytes, milliseconds, functions, tokens, fuel) is not finished.
- Regression rule after ratification: a budget breach blocks merge unless waived in the PR with a measured reason. Waivers expire at the next release train.

## 11. Risk register

| ID | Risk | L/I | Mitigation | Trigger to re-plan |
|---|---|---|---|---|
| R-V2-1 | Recursive traversal finds too few functions on entry-less raw firmware | M/H | Analyst-declared code ranges (P2-01) labeled as analyst provenance | Fixture corpus shows systematic misses |
| R-V2-2 | Structured decompilation output misread as verified semantics | M/H | Experimental labels, diagnostics in every header, MCV rules | User reports of over-trust in testing |
| R-V2-3 | Converter output in Python/Ruby implied compilable | M/M | Helper placeholders named in header (MCV-5), no compile claims | Any support issue implying recompilation expectation |
| R-V2-4 | Live Code request storms freeze the WebView under rapid selection | M/M | Debounce, generation counters, job cancellation (P2-05/P2-06) | Screenshot harness shows stale frames |
| R-V2-5 | Virtualization breaks find-in-page and keyboard navigation | L/M | Keep windowed paging semantics identical; keyboard tests in P2-10 | Regression in screenshot or store tests |
| R-V2-6 | Whole-program conversion explodes output size on huge binaries | M/M | Hard caps, dedupe, coverage footer (MCV-8) | Baseline breach in P2-09 measurements |
| R-V2-7 | Signing lead time blocks stable promotion again | M/M | Unsigned artifacts with clear warnings; fail-closed promotion already implemented | Certificate procurement decision |
| R-V2-8 | Scope creep from adjacent wishes (GPU, AI inference, new formats) | H/M | Research backlog section 12; spikes need ADRs and measured triggers | Any phase slip attributed to backlog items |

## 12. Research backlog (explicitly not scheduled)

- GPU conversion/rendering revisit: only on the ADR-0019 triggers (workspace MSRV decision for wgpu, or a measured workload where transfer plus dispatch still wins).
- Native AI inference for function naming or summarization: only with a named task, pinned model provenance, licence evidence, and an eval set (ADR-0018 conditions).
- DWARF/PDB assisted recovery: evidence rules first (provenance, redistribution, staleness), then a spike ADR. Not assumed available for stripped binaries.
- Whole-program decompilation correctness scoring: needs a labeled corpus and human-reviewed ground truth before any ratio is published.
- Additional target languages beyond the six in P2-04: each new renderer is a golden-test obligation, not a flag flip.

## 14. File-level implementation map

Paths are the current on-disk locations. A task that needs a new file names it here first; unlisted new files require updating this map in the same commit series.

### 14.1 Rust (`crates/`, `desktop/`)

| Concern | Files | PLAN-2 phases |
|---|---|---|
| Shared DTOs and errors | `crates/shared-types/src/lib.rs` | P2-01 region DTO, P2-03 selection contract v2 |
| Service facade and wire DTOs | `crates/app-services/src/lib.rs` | P2-01 entry windows, P2-04 convert DTOs, P2-06 job DTOs |
| Core disassembly and persistence | `crates/app-core/src/lib.rs`, `crates/project-store/src/lib.rs` | P2-01 traversal, P2-02 function and xref stores |
| Decoder seam and x86 provider | `crates/disassembler/src/lib.rs`, `crates/architecture-x86/src/lib.rs`, `crates/architecture-arm/src/lib.rs`, `crates/architecture-riscv/src/lib.rs`, `crates/architecture-misc/src/lib.rs` | P2-01, P2-11 differential corpus |
| IR and lifting | `crates/intermediate-representation/src/lib.rs` and its lift module | P2-03 structured regions input |
| CFG, dataflow, types | `crates/analysis-controlflow/src/lib.rs`, `crates/analysis-dataflow/src/lib.rs`, `crates/analysis-types/src/lib.rs`, `crates/analysis-static/src/lib.rs` | P2-02, P2-03 |
| Decompiler core and native | `crates/decompiler-core/src/lib.rs`, `crates/decompiler-native/src/lib.rs`, `crates/decompiler-native/src/convert.rs` | P2-03 M6-M8, P2-04 converter and whole-program assembly |
| External adapters (reference only) | `crates/decompiler-adapter-ghidra/`, `crates/decompiler-adapter-rizin/` | P2-03 comparison in tests, no runtime dependency |
| MCP protocol and server | `crates/mcp-protocol/src/lib.rs`, `crates/mcp-server/src/lib.rs`, `crates/mcp-server/src/bin/ravel-mcp.rs` | P2-08 conversion tools |
| Tasks and events | `crates/task-scheduler/src/lib.rs`, `crates/event-system/src/lib.rs`, `crates/telemetry/src/lib.rs` | P2-06 streaming jobs |
| Shell translation layer | `desktop/tauri-app/src/lib.rs`, `desktop/tauri-app/tauri.conf.json` | P2-04/P2-08 commands, P2-12 packaging |
| Intelligence and diff engines | `crates/binary-intelligence/src/lib.rs`, `crates/binary-diff/src/lib.rs` | P2-02 xrefs input, P2-07 kernel adoption checks |
| Formats and loader | `crates/binary-elf/`, `crates/binary-pe/`, `crates/binary-mach-o/`, `crates/binary-firmware/`, `crates/binary-wasm/`, `crates/binary-managed/`, `crates/binary-loader/` | P2-01 entry sets per format |
| Security and release policy | `crates/security-audit/src/lib.rs`, `crates/release-engineering/src/lib.rs`, `crates/performance-core/src/lib.rs` | P2-11, P2-12 |

### 14.2 C (`crates/native-probe/native/`, pure C11)

| File | Exports used by PLAN-2 | Consumer |
|---|---|---|
| `ravel_checksums.c` | FNV-1a64 (`probe_fnv1a64`), Adler-32, histogram | P2-04 dedupe fingerprint; P2-07 re-benchmark only |
| `ravel_crc32.c` | CRC32 | Existing consumers; converter body checksums in tests |
| `ravel_strings.c` | ASCII and UTF-16LE string scan with caps | P2-02 string xrefs input (existing intelligence path) |
| `ravel_probe.h` | Shared C ABI v1 surface for every kernel above | Wrapper verification in `crates/native-probe/src/lib.rs` |

Rules: no new C symbols in PLAN-2 without a spike ADR (section 8). New kernels, if ever justified, follow ADR-0019 semver: additive symbols only, wrapper rejects ABI mismatch, old symbols stay one release.

### 14.3 C++ (`crates/native-probe/native/`, C++17 subset, exceptions and RTTI off)

| File | Kernels | PLAN-2 use |
|---|---|---|
| `ravel_probe.cpp` | BMH find and find-all (runtime AVX2 dispatch), Aho-Corasick, windowed entropy, structural fingerprint, constant folding, AVX2 probe | P2-07 adoption decisions; entropy bands feed P2-01 region labels via existing Rust mirrors |
| `ravel_graph.cpp` | CSR build, bitset dominators, BFS levels | P2-04 callees-first ordering (adopted); P2-03 region helpers where re-benchmarked |
| `ravel_debug_linux.cpp` | ptrace attach, register read, detach (Linux only) | Unchanged; consent gating stays in Rust (`debugger-core`) |

Caps are revalidated inside the kernels (pattern counts and bytes, node caps, output caps with truncation flags), never trusted from callers.

### 14.4 Python (`python/`)

| File | Contents | PLAN-2 work |
|---|---|---|
| `python/ravel_client.py` | Stdlib NDJSON client, handshake, typed errors, one helper per MCP tool, conversion helpers with client-side language and cap validation | P2-08 done for conversion; future tools follow the same validation pattern |
| `python/test_ravel_client.py` | Stub-transport unit tests, env-gated live smoke against `RAVEL_MCP_BIN` | P2-08 conversion validation tests done; live conversion smoke rides the same gate |
| `python/examples/convert_binary.py` (new in P2-08 follow-up) | Cookbook: import or select a fixture image, convert one function and the whole program to Python and Rust, print coverage footer | Scheduled inside P2-08; must run against the live smoke path in docs, not claim execution in unit tests |
| `docs/architecture/mcp-python-parity.md` | Tool, tier, helper, and UI surface table | Updated with the two conversion tools; any future tool updates all three lists in one change series |

### 14.5 TypeScript (`frontend/src/`)

| Area | Files | PLAN-2 work |
|---|---|---|
| Contracts | `contracts/dto.ts` | Guards for every new DTO (region, selection v2, job, conversion); unknown narrowing only |
| IPC | `services/ipc-client.ts` | One typed method per command, mirrors for MCP names where applicable |
| Stores | `stores/project-store.ts`, `stores/workspace-store.ts`, `stores/ui-store.ts` | Selection contract state, integer dimensions, job state cache, history stack |
| Shell frame | `shell/ravel-app.ts`, `shell/topbar.ts`, `shell/workspace-view.ts`, `shell/command-palette.ts` | Splitters (done), history navigation, palette completeness, help generated from handler table |
| Live surfaces | `panels/settings-panel.ts` (Inspector host), `panels/assembly-view.ts`, `panels/pseudocode-view.ts`, `panels/code-editor.ts` | Live Code sidebar (done core), entry-first windows (done), virtualized listings (P2-09) |
| Analysis panels | `panels/graph-view.ts`, `panels/hex-view.ts`, `panels/image-panel.ts`, `panels/diff-panel.ts`, `panels/intelligence-panel.ts`, `panels/debugger-panel.ts` | Region labels, xref panels, job progress surfaces |
| AI and MCP | `panels/ai-panel.ts`, `panels/mcp-monitor.ts` | Target picker (done), converted-code context section (P2-08.007) |
| Project flow | `panels/project-panel.ts`, `panels/centre-panel.ts`, `panels/onboarding-panel.ts` | Zone separation (done), import tiles (done), region marks UI (P2-01) |
| Ops panels | `panels/settings-center.ts`, `panels/release-center.ts`, `panels/engineering-health.ts`, `panels/evidence-cabinet.ts`, `panels/plugin-manager.ts`, `panels/console-panel.ts` | Presets (done core), job progress, release evidence links |
| Styles | `styles/tokens.css`, `styles/base.css` | Graphite and amber tokens frozen; new semantic tokens only with a consumer in the same change |
| Tests | `scripts/test-stores.mjs`, screenshot harness (P2-00) | Contract assertions per store change; screenshot landmarks per view |

## 15. Sprint sequence and commit discipline

Standing repo rule: commit after every change touching at most 3 files. Each sprint below ends with the listed verification commands green before the next sprint starts.

| Sprint | Phases | Entry condition | Exit verification |
|---|---|---|---|
| S1 Baseline integrity | P2-00 | Mainline green | Store tests, screenshot harness twice green, resizing produces zero OK save lines |
| S2 Conversion backend | P2-04 (single + whole-program), P2-08 backend | P2-03 pseudocode text shape frozen for fixtures | `cargo test -p decompiler-native -p app-services -p mcp-server`, boundary checker, SBOM checker |
| S3 Live code UI | P2-05 core, P2-03.001 contract v2 | S2 DTOs on the wire | `npm run build`, `npm run test:stores`, screenshot sequence reviewed |
| S4 Deep analysis I | P2-01 region model and traversal, P2-02 function/xref store | S3 selection contract live | Fixture region and xref assertions, differential spot check |
| S5 Deep analysis II | P2-03 structured regions, P2-06 streaming jobs | S4 stores populated | Job cancel test, golden pseudocode review |
| S6 Scale | P2-07 kernel adoption round two, P2-09 virtualization and budgets | S5 measurements exist | Bench JSONs appended, DOM row cap test, budget ratification PR |
| S7 Intelligence wiring | P2-08.007 investigator converted-code context, AI panel job states | S2/S6 stable | Python suite, live smoke where binary available |
| S8 Release | P2-10 completion, P2-11 campaigns, P2-12 matrices | All prior gates green | Full CI, screenshot set, install transcripts, release record |

Critical path: S4 region model blocks honest Assembly defaults; S5 contract v2 blocks complete sidebar data; S6 benchmarks block any new native adoption claim. UI polish that does not depend on the critical path (P2-10 items) may proceed in parallel only when it touches no contract files.

## 16. Metrics and evidence templates

### 16.1 Baseline JSON shape (all PLAN-2 measurements)

| Field | Meaning |
|---|---|
| `schema_version` | Template version for this file (start at 1) |
| `created_at`, `commit` | When and at which commit the measurement ran |
| `toolchain` | Rust version, profile (debug/release), target triple, native sanitize flag state |
| `corpus` | Fixture name, corpus version, image SHA-256 where applicable |
| `measurements[]` | One row per measured operation: name, unit, raw runs array, median, min, max, cap context |
| `verdicts[]` | Per-kernel or per-feature sentences naming the winner and the measured factor; losers stay listed |

### 16.2 Screenshot evidence minimum set

Per release candidate: overview (no project and project open), assembly at entry, pseudocode tab, live sidebar with C conversion, settings center, AI investigator with one prepared context, graph view, hex view. Each PNG carries the commit in its CI artifact name. Landmark assertions check product strings that must exist and forbidden patterns that must not (status chips in topbar, em dash in frontend product copy, gradient backgrounds in `frontend/src`).

### 16.3 Differential report fields

Per architecture and format: corpus version, instruction agreement ratio against the dev oracle, candidate count delta, known-divergence list with reasons. Ratios are published as measured, never rounded into marketing claims, and a widening corpus may legitimately lower a ratio; the report says so.

## 17. Per-language deep dives

### 17.1 Rust

- Error discipline: `RavelError` variants at crate boundaries, `ApiError` mapping only in app-services, no `unwrap` outside tests and startup invariants.
- DTO discipline: wire structs in app-services (or shared-types for cross-crate facts), `API_VERSION` bump on breaking change, additive fields only within a version.
- Concurrency: analysis on scheduler threads with cancellation tokens (P2-06); UI-facing calls stay bounded and never block the shell event loop.
- Testing: unit tests beside tricky pure logic (region rules, converter lines, ordering), flow tests in app-services for DTO windows, contract tests for MCP schemas.

### 17.2 C

- Inventory is frozen for PLAN-2 (section 14.2). Work consists of adoption verification and fuzz corpus growth, not new symbols.
- Any future kernel must publish: ABI signature, ownership and threading contract in the header, caps with truncation behavior, sanitizer-clean fuzz run, and a Rust wrapper test proving error-code mapping.

### 17.3 C++ and adoption matrix

| Kernel | Current production consumer | PLAN-2 verdict |
|---|---|---|
| BMH find-all + AVX2 dispatch | Search paths and tests | Keep; re-benchmark only on corpus change |
| Aho-Corasick | Signature packs in binary-intelligence (fallback-safe) | Keep |
| Structural fingerprint | Diff prefilter in binary-diff (verified equality after) | Keep |
| BFS levels (`ravel_graph.cpp`) | Whole-program conversion ordering | Adopted in P2-04 |
| Dominators (`ravel_graph.cpp`) | Tests and analysis mirrors | Adopt only with a P2-07 release-profile win |
| Windowed entropy | Intelligence mirrors in Rust | Stay Rust until zero-copy input exists (NCC-13 verdict) |
| Constant folding | Rust lifter mirror | Stay Rust until zero-copy columnar IR exists |
| Histogram and checksums | Rust mirrors; FNV now used for conversion dedupe | FNV adopted for dedupe; histogram stays Rust |

### 17.4 Python

- Stdlib only; no new dependencies. Transport is NDJSON over stdio with the existing handshake and bounded reader.
- Client-side validation mirrors server caps (bytes window 4096, conversion languages enum, convert-all cap 64) so misuse fails before dispatch, with `ValueError` naming the bound.
- Every new MCP tool lands in four places in one change series: server definition, server dispatch, client helper, parity doc row, plus stub test and live smoke coverage.

### 17.5 TypeScript

- Stack remains Lit plus strict TypeScript, no React, no Electron (standing ADR).
- Panels consume DTOs through guards in `contracts/dto.ts`; raw `unknown` never reaches rendering.
- Motion: functional fades and transitions only (part 2 rule), reduced-motion honored through token durations, no layout-shifting transforms on interactive elements.
- Accessibility floor: every control reachable by keyboard, visible focus ring, selection never conveyed by color alone, splitter keyboard operation with valuetext.
- Performance floor: listings virtualized or windowed (P2-09), selection-driven loads debounced with generation guards (P2-05 pattern), no per-render allocations of full instruction arrays beyond the DTO window.

## 18. Acceptance checklists per phase

- P2-00: resizing 10 s produces zero OK layout-save lines; fractional splitter drags persist integers; screenshot harness runs twice green.
- P2-01: fixture region maps asserted; recursive traversal starts from proven entries; linear sweep requires explicit analyst action and labels its region.
- P2-02: rename propagates to all views same frame; xref counts match fixture ground truth; unresolved indirect edges counted in UI.
- P2-03: inspector shows real type fields or per-field unavailable reasons; structured pseudocode goldens reviewed; diagnostics visible per function.
- P2-04: six language goldens pass MCV-9 sanity; unknown lines preserved; whole-program footer counts match DTO fields.
- P2-05: three rapid selection changes end on the correct function code; language switch re-renders without re-decompiling in the panel beyond one IPC call; copy puts exact code on the clipboard in desktop runs.
- P2-06: cancel returns control under 1 s on the large fixture; partial results labeled; no orphan threads after cancel (test-asserted).
- P2-07: each adoption has bench JSON and fault-injection fallback test; rejected kernels have refreshed verdicts.
- P2-08: Python converts a fixture function to Rust byte-identical to the UI path; MCP denial tiers unchanged for existing tools.
- P2-09: DOM rows bounded at 100k instructions; budgets ratified or waived with measurements in the PR.
- P2-10: screenshot set current for the release commit; keyboard-only path reaches every PLAN-2 feature; grep gates green.
- P2-11: converter fuzz clean or seeds committed with fixes; differential ratios published; SBOM and boundary checkers green.
- P2-12: install transcripts per claimed target; checksums and SBOM published; notes contain zero untested-target claims.

## 19. Release gate for PLAN-2

A PLAN-2 release is ready when all of the following hold, each with its artifact attached:

- Analysis starts from proven entries on every fixture; linear sweep exists only as a labeled analyst action (P2-01 evidence).
- Selection contract v2 reaches every view; the sidebar shows live code for the selected function in all six languages (P2-03/P2-05 screenshots).
- Whole-program conversion produces ordered, deduplicated output with a coverage footer on the fixture corpus (P2-04 goldens, P2-08 Python parity).
- Jobs are cancellable with honest partials; budgets are green or waived with measurements (P2-06/P2-09).
- Differential ratios, fuzz campaign status, SBOM checker, and boundary checker are green in CI for the release commit (P2-11).
- Install matrix transcripts cover every claimed target; release notes contain zero untested-target claims (P2-12).

Any criterion failing means the release is not claimed ready, per the PLAN-1 section 46 rule this plan inherits unchanged.
