# Licence & Legal Report (PHASE-00 · TASK-00.04.002–003) — v1, re-audit PHASE-13

RAVEL's own licence is **not yet chosen** (maintainer decision before first public release;
until then: all rights reserved, source-visible in this repo). This report covers dependencies.

## Rust crates (PHASE-01 pins) — all permissive

| Crate | Licence (verify at pin time in CI via cargo-deny) |
|---|---|
| serde, serde_json, thiserror, tokio, tracing, tracing-subscriber | MIT / Apache-2.0 |
| rusqlite + bundled SQLite | MIT; SQLite amalgamation is public domain |
| uuid | MIT / Apache-2.0 |
| object (PHASE-02) | MIT / Apache-2.0 |
| iced-x86 (PHASE-03) | MIT |
| capstone-sys/Capstone (PHASE-03) | BSD-style (C lib) — verify vendoring terms before redistribution |
| petgraph (PHASE-04) | MIT / Apache-2.0 |
| rmcp (PHASE-08) | MIT / Apache-2.0 (docs.rs) |
| wasmtime (PHASE-12) | Apache-2.0 (some crates WITH LLVM-exception — verify per crate) |

CI gate: `deny.toml` (PHASE-01) fails the build on non-allowlisted crates/licences/advisories.
Allowlist grows only by ADR + this file's amendment.

## Frontend (npm)

lit (BSD-3-Clause), vite + rollup/esbuild tooling (MIT), typescript (Apache-2.0),
@tauri-apps/api + plugin-dialog (MIT/Apache-2.0). `npm audit` runs in CI.

## External engines (never bundled by default — PLAN ADR-0008)

| Engine | Licence | RAVEL stance |
|---|---|---|
| Ghidra (incl. decompiler/P-code) | Apache-2.0 | User-installed; adapter talks to it as subprocess. Bundling requires separate legal review (PLAN §39). |
| Rizin | LGPL-3.0 core; **some bundled disassemblers GPL-3.0** | User-installed; ⚠️ redistribution audit mandatory before any bundle discussion (RISK-02). |
| radare2 (fallback reference) | GPL-3.0 (nuanced library terms) | Reference only unless audited. |
| Frida (PHASE-10) | wxWindows Library Licence / GPL-nuanced per component | Adapter only; verify per-component before shipping integration. |
| GDB / LLDB | GPLv3 / Apache-2.0+LLVM-exception | External subprocesses; no linking. |
| IDA / Binary Ninja / Hopper / JEB | Proprietary | **Never dependencies.** Differential reference only where team licences permit test use. |

## Product legal notes

- RAVEL does **not** circumvent DRM or facilitate unauthorised access; docs/About must state
  authorised-use scope (interoperability, security research, education, defence, IR).
- No affiliation/trademark claim vs. Ghidra, IDA, Binary Ninja, radare2/Rizin/Cutter, Hopper, JEB.
- Fixture corpus must be licence-clean: self-built or CI-generated binaries from source we may
  redistribute (PLAN App. K.4); third-party samples stay local-only, never committed.
- Export of reports containing analyst-derived data from third-party binaries is the analyst's
  responsibility; RAVEL labels provenance to support that judgement.
