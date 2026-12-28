# RAVEL Glossary

Canonical domain language (domain-modeling). Implementation-bearing detail lives in
`PLAN.md` Appendices B–K; this file defines *terms only*.

- **Image** — one parsed binary artifact (a specific file hash) inside a project.
- **Address space (AS)** — a loaded view of an image: segments mapped at their VAs.
- **RVA** — offset from an image's preferred base. RAVEL stores `AddrRef{image, space, rva}`;
  VA is display/debug only (ASLR-safe).
- **Slide** — runtime VA minus preferred VA for a loaded module in a debug session.
- **Varnode** — a typed storage slot (register slice, stack slot, memory cell, temp).
- **IR / SSA view** — architecture-independent intermediate representation; SSA is a derived view.
- **Function candidate vs function** — a *candidate* passed heuristic thresholds with
  confidence+rationale; a *function* is analyst-confirmed or symbol-confirmed. Never conflated in UI.
- **Xref** — a typed, provenance-stamped reference between addresses/nodes (kind: call/jump/data/string…).
- **Provenance** — who produced a fact: Analyst, Parser, Pass(name,version), Backend(name,version), AI, Runtime.
- **Confidence** — `Confirmed|High|Medium|Low|Unknown` plus mandatory rationale. Bare percentages are corpus metrics only.
- **Evidence** — a resolvable reference backing an AI/analysis claim; claims without it are hypotheses.
- **Observed / Inferred / Hypothesis / Open question** — the four mandatory classes of AI findings.
- **Analysis run** — one execution of a pass against one image version; results are versioned, superseded, never silently rewritten.
- **Project** — the analyst's unit of work: one directory (SQLite + artifacts), possibly several images.
- **Backend** — an external engine (Ghidra, Rizin, GDB, LLDB, Frida) behind an adapter seam; never the system of record.
- **Plugin** — a manifest-declared extension; kind ∈ format/arch/analysis/decompiler/debugger/UI/panel/script.
- **Capability** — a declared, user-approved permission a plugin/tool may exercise (read/create/execute/export classes).
- **Tier (T0–T5)** — MCP/AI permission class: read-only, analysis, project-modify, process-interact, execute, export.
- **Sandbox session** — the *only* consented, isolated execution context for a target process.
- **Source map** — mapping between pseudocode spans and IR ops/addresses.
