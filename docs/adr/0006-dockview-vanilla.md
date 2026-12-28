# ADR-0006 — Dockview vanilla TypeScript hosts Lit panels

- **Status:** Accepted (2026-12-29); ⚠️ code spike pending at PHASE-06 entry (spikes.md SPIKE-4)
- **Context:** The workspace needs IDE-class docking (tabs, splits, floating, pop-out,
  serialisable layout). Candidates: Dockview (vanilla/React/Vue bindings), hand-rolled manager.
- **Decision:** Dockview's framework-agnostic vanilla TS API (`dockview` package) hosts our
  Lit custom elements. No React bindings. Layout serialises into the project DB
  (`workspace_layout`) with corruption fallback to a default layout.
- **Consequences:** (+) zero-dependency, maintained docking instead of reinventing it.
  (−) Shadow DOM lifecycle/focus/popout behaviour with Lit elements is the known unknown —
  the PHASE-06 spike must prove: mount/unmount listener cleanup, focus retention, popout
  panel communication, layout restore after restart.
- **Revisit trigger:** spike failure on any criterion above → hand-rolled panel manager behind
  the same `ravel-workspace` interface (no panel code changes).
