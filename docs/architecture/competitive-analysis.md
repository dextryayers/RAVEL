# Competitive Capability Analysis (PHASE-00 · TASK-00.01.003)

Method: capability-class verification against vendor documentation
(2026-12-29). We compare **classes of capability and architectural stance**,
never interfaces, layouts, or branding — no interface is copied (PLAN §5).
Re-verified at PHASE-13 before any public capability claim.

| Tool | Strength to learn from | Limitation / RAVEL opening | RAVEL stance |
|---|---|---|---|
| Ghidra (NSA, Apache-2.0) | Mature decompiler + P-code IR, huge processor-module coverage, headless analyzer, debugger integrations. The bar for decompilation quality. | Java platform weight; UI/UX and AI/MCP are not its centre. | Optional adapter (PHASE-05); P-code informs RAVEL IR design (ADR-0003) without becoming it. |
| IDA Pro (commercial) | Gold-standard interactive disassembly, plugin ecosystem, debugger suite. | Proprietary, costly, closed core. | Never a dependency; differential reference only where licensed (legal review, P00). |
| Binary Ninja (commercial) | Clean API/headless, BNIL layered IRs, readable decompiler output, automation story. | Proprietary tiers gate headless/architectures. | Learn the layered-IR + API lesson (ADR-0003/0011); no dependency. |
| radare2 / Rizin + Cutter | Broad arch/format coverage, scriptable, free (Rizin LGPL-3.0; some disassembler components GPL-3.0 — licence audit required). | CLI-first ergonomics; decompiler is a plugin, not core. | Rizin as optional adapter (PHASE-05) after licence audit; desktop UX first. |
| Hopper (commercial) | Polished macOS disassembly/decompilation UX. | Platform/commercial limits. | Cross-platform workstation polish is the opening (PHASE-06/07). |
| JEB (commercial) | Managed/Android (DEX/Java/.NET) depth. | Niche-priced. | Managed support phased honestly (PHASE-11), no MVP parity claim. |
| x64dbg / WinDbg-class debuggers | Deep dynamic debugging. | Windows-centric, not a static-analysis platform. | Debugger adapters over GDB/LLDB/Frida/DAP (ADR-0009); RAVEL owns session UX + sandbox, not a new debugger core. |

## RAVEL differentiation (verifiable claims only)

1. **Independent Rust core** — own loaders, IR, graph, project store as the
   system of record; engines are replaceable adapters (ADR-0002).
2. **MCP-native** — an embedded, permission-tiered MCP server makes external
   AI agents first-class users of the same analysis (PHASE-08).
3. **Evidence-based internal AI** — every observed claim cites resolvable
   evidence or is labelled hypothesis/open question (PHASE-09).
4. **Sandboxed WASM plugins** by default; native only trusted + approved
   (ADR-0010, PHASE-12).
5. **Local-first privacy** — full static analysis offline; egress explicit.

## Anti-goals this analysis enforces

No feature parity checklist copied from any tool; no "better than X"
marketing without differential corpus evidence (PLAN §9/§37); proprietary
engines never become runtime dependencies; capability claims graduate only
via fixture evidence.
