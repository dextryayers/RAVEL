# RAVEL Risk Register (PHASE-00 · TASK-00.04.004)

Seeded from `PLAN.md` §45 at PHASE-00 exit (2026-12-29). Re-scored at every
phase exit (PLAN §44); likelihood/impact use L/M/H. Owners are phases —
a risk without a mitigation phase is monitoring-only until one is assigned.

| ID | Risk | L/I | Mitigation (phase) | Contingency |
|---|---|---|---|---|
| RISK-01 | MCP spec/`rmcp` drift breaks transports/contracts | M/H | P00 gap analysis; isolation in `mcp-protocol` (00, 08) | Hand-rolled spec implementation behind same trait |
| RISK-02 | Licence traps (Rizin GPL parts, Frida, bundling) | M/H | P00 audit; user-installed backends default (00, 05, 14) | Ship without that backend; document |
| RISK-03 | WebKitGTK/WebView variance (CM6/Dockview/Sigma) | H/M | P06 spikes ×3 OS; matrix 13 | Downgrade features per-platform honestly |
| RISK-04 | Crate sprawl / circular deps | M/M | §14 consolidation; CI boundary checks (01) ✅ landed | Merge crates; lint rules |
| RISK-05 | Tokio↔Tauri runtime friction | M/M | P01 spike; seams in app-services ✅ (sync services, no async runtime in shell path) | Dedicated service threads |
| RISK-06 | Hostile-file parser crash/OOM | M/H | Bounds+fuzz from 02; §37 gates | Parser subprocess isolation (research) |
| RISK-07 | Arch semantic bugs (Thumb, delay slots) | M/H | Goldens + differential (03) | Mark arch beta with narrower claims |
| RISK-08 | IR lifter gaps | M/M | SideEffect visibility; coverage metrics (04) | Adapter pseudocode carries MVP |
| RISK-09 | Whole-program analysis too slow | M/M | Incremental passes; budgets (04, 13) | Scope-limited passes + partial state UX |
| RISK-10 | Ghidra headless fragility | M/M | Version matrix; subprocess isolation (05) | Rizin/native fallback messaging |
| RISK-11 | Native decompiler plateau below adapters | H/M | Milestones M1–M8 gated (05, 13) | Adapters remain primary; native stays experimental honestly |
| RISK-12 | Cross-view sync bugs | M/M | Single selection model (07) | Degrade to explicit "sync" actions |
| RISK-13 | Huge-graph rendering jank | M/M | Sigma+decimation (07, 13) | Slice-based graph exploration |
| RISK-14 | Prompt injection via binary strings/tool output | M/H | Data labelling; tier gate; approval (08, 09) | Disable AI/MCP write tiers by policy |
| RISK-15 | AI hallucinated evidence | M/H | ID validation layer (§29) | Findings quarantined behind warning |
| RISK-16 | Sandbox escape via debugger backend | L/H | Least-privilege sessions; audits (10, 13) | Disable affected backend/platform |
| RISK-17 | Indicator false positives | H/M | Evidence+wording discipline (11) | Retire/retune rules with corpus data |
| RISK-18 | WASI component churn | M/M | Isolation in plugin-runtime (12) | Pin runtime; plugin-api versioning |
| RISK-19 | Late performance debt | M/H | Baselines from P01 ✅ (`benchmarks/results/`); budgets P13 | Descope large-scale claims |
| RISK-20 | Signing/notarisation delays | M/M | Start P14 prep in P13 | Beta unsigned w/ clear warnings |

## Review cadence

- **Phase exits (§44):** re-score L/I, move mitigations to ✅-landed where
  evidence exists (test/CI artifact linked), open ADR if a contingency fires.
- **Immediate re-score triggers:** dependency/toolchain bump, new external
  backend, first fuzz finding class, first cross-platform UI spike result.
- Threat-model items live in `docs/security/threat-model.md`; licence items
  in `docs/legal/licence-report.md`. This register tracks delivery risk,
  those track security/legal risk — cross-link, don't duplicate.
