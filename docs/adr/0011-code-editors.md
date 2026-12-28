# ADR-0011 — CodeMirror 6 for code views; custom virtualised hex view

- **Status:** Accepted (2026-12-29)
- **Context:** Assembly/pseudocode viewers need syntax colouring, decorations (xrefs, comments,
  current-PC), large-document handling, and source-map sync. Monaco is heavyweight and pulls a
  second editor ecosystem; fully custom text editors are an accessibility/perf swamp.
- **Decision:** CodeMirror 6 (modular, accessible) for assembly + pseudocode, mostly
  read-only (annotations via decorations/gutters, edits flow through domain commands).
  Hex view is custom-virtualised (byte-column rendering is not CM6's strength).
- **Consequences:** (+) mature keyboard/AX behaviour for free; extensions seam tests in PHASE-07.
  (−) CM6 large-doc virtualisation still needs range-window fetching from Rust (no whole-binary
  documents) — the IPC pagination rules (ADR-0012) are load-bearing here.
- **Revisit trigger:** CM6 cannot hold frame budgets at 10⁶-instruction windows on reference
  hardware (PHASE-13) → custom canvas text rendering for assembly only.
