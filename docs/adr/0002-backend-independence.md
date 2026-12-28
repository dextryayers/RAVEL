# ADR-0002 — Backend independence (RAVEL model is the system of record)

- **Status:** Accepted (2026-12-29)
- **Context:** Ghidra/Rizin give mature decompilation today, but coupling the project format,
  UI, MCP, and AI to either engine would make RAVEL a shell and inherit their licences
  (Rizin has GPL-3.0 bundled components), lifecycles, and failure modes.
- **Decision:** All formats/IR/graph/projects are RAVEL's own (PLAN §14, App. B–F).
  Ghidra/Rizin/debuggers are subprocess adapters; their output is validated, normalised into
  RAVEL types, and stored with `Provenance::Backend{name,version}`. Analyst facts shadow
  backend facts (precedence in PLAN App. B.3) and are never overwritten by re-runs.
- **Consequences:** (+) uninstalling every backend still opens, navigates, and preserves all
  analyst work (PHASE-05 acceptance test). (−) Adapter normalisers are critical code that must
  track upstream output formats per version.
- **Revisit trigger:** if an adapter's normalised coverage proves thinner than direct coupling
  needs for a specific feature — amend per-feature, never wholesale.
