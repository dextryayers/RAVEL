# Architecture Decision Records

One decision per file: `NNNN-short-title.md`. Format: Status → Context → Decision →
Consequences → Revisit trigger. New ADR required for: stack changes, seam changes
(PLAN App. C), schema/licence changes, dependency additions outside the allowlist,
toolchain bumps, and any change to a §9 capability tier claim.

| ADR | Decision | Status |
|---|---|---|
| 0001 | Rust + Tauri 2 + Lit + TypeScript is the mandated stack | Accepted |
| 0002 | Backend independence: RAVEL model is system of record | Accepted |
| 0003 | Own the IR (P-code/LLVM/VEX-informed), SSA as derived view | Accepted |
| 0004 | SQLite via rusqlite (bundled), single-writer per project | Accepted (spike: project-store) |
| 0005 | MCP server on official `rmcp` SDK behind `mcp-protocol` seam | Accepted, code spike at PHASE-08 entry |
| 0006 | Dockview vanilla TS hosts Lit panels | Accepted, code spike at PHASE-06 entry |
| 0007 | Sigma.js (WebGL) large graphs; Canvas small; no DOM-per-node | Accepted |
| 0008 | Decompiler honesty: adapters now, native graduates by differential gates | Accepted |
| 0009 | Debugger/instrumentation is adapters over GDB/LLDB/Frida/DAP | Accepted |
| 0010 | Plugins: WASM/WASI sandboxed default; native = trusted+approved | Accepted |
| 0011 | CodeMirror 6 for code views; custom virtualised hex view | Accepted |
| 0012 | Typed, paginated, validated IPC/MCP payloads (no whole-dump JSON) | Accepted |
| 0013 | Native language boundaries: Rust owns canonical state; C++/C behind tested seams (`cxx` preferred, C ABI audited) | Accepted (spike: `native-probe`) |
| 0014 | LLVM integration is spike-gated — no adoption without build/size/differential evidence | Accepted (not adopted) |

PLAN.md §13 carries the same decisions in summary form; this directory is normative detail.
