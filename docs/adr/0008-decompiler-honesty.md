# ADR-0008 — Decompiler honesty: adapters now, native graduates by evidence

- **Status:** Accepted (2026-12-29)
- **Context:** Mature decompilation (Ghidra-class) is years of specialised work; pretending
  otherwise destroys trust. Skipping adapters makes MVP pseudocode impossible.
- **Decision:** PHASE-05 ships Ghidra/Rizin adapters normalised into RAVEL types. The native
  decompiler progresses through milestones M1–M8 (PLAN §20) and is labelled experimental in
  UI until differential corpus metrics (PLAN App. K.4) justify promotion. UI always shows
  pseudocode provenance (backend + version, or "RAVEL native (experimental)").
- **Consequences:** (+) users get pseudocode in MVP; quality claims stay falsifiable.
  (−) Two permanent test burdens: adapter contract fixtures per backend version, and the
  native-vs-adapter differential corpus.
- **Revisit trigger:** native reaches adapter parity on the corpus (promote), or stalls two
  gates (keep experimental, invest in adapters — recorded openly in PLAN §9 tiering).
