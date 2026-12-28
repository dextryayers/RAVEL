# ADR-0003 — Own the IR; SSA as a derived view

- **Status:** Accepted (2026-12-29)
- **Context:** Decompilation needs an architecture-independent IR. Candidates: adopt Ghidra
  P-code as internal IR, adopt LLVM IR, or build RAVEL IR informed by both (+ VEX side-effect
  explicitness).
- **Decision:** RAVEL owns its IR (PLAN §19, App. D): varnodes, explicit widths, flag
  varnodes, `SideEffect` escape hatch that is *visible*, source-address mapping on every op.
  Base form is non-SSA; SSA is a cached derived view. Changing lifters must not change the IR schema.
- **Consequences:** (+) independence, uniform x86/ARM lifting test (block-graph isomorphism),
  every consumer (decompiler, AI, diff) shares one semantics. (−) Lifter cost per architecture —
  measured by golden-file coverage before capability claims.
- **Revisit trigger:** if lifter cost/coverage stalls native decompiler milestones for two
  consecutive phase gates, re-evaluate P-code-as-imported-IR (still behind the same seam).
