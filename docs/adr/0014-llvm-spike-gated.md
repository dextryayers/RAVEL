# ADR-0014 — LLVM integration is spike-gated (no adoption without evidence)

- **Status:** Accepted (2026-12-29, PLAN-1 PHASE-01)
- **Context:** LLVM MC/Object is the obvious C++ second opinion for decoding and
  object reading, but it is also the heaviest candidate dependency: large build,
  fast-moving C++ APIs, per-OS toolchain variance, and packaging weight. Incumbent
  providers (iced-x86 for x86, Capstone-class C for ARM/RISC-V/MIPS/PPC) already
  cover the MVP matrix behind the normalised model.
- **Decision:** LLVM is **not adopted** by this ADR. PHASE-01/04 must run a
  time-boxed spike and record, per candidate (MC disassembly second opinion,
  Object reader differential): build time and size delta on Linux/Windows/macOS
  runners; licence confirmation (upstream releases: Apache-2.0 with LLVM
  exception — verified on llvm.org 2026-12-29); API-stability exposure across one
  LLVM release step; differential agreement/disagreement vs incumbent providers on
  the golden corpus; and static-vs-dynamic packaging cost. Adoption requires an
  amendment to this ADR moving it to “Adopted” with those numbers attached;
  rejection keeps LLVM as an optional external adapter or drops it. Either way,
  LLVM output must pass through the same normaliser + provenance path as every
  other backend (ADR-0002) and must never become the canonical parser.
- **Consequences:** (+) adoption stays reversible and evidence-priced; (−) the
  second-opinion decoder arrives later than a blind integration would. If the
  spike shows no differential value over incumbents, the correct outcome is a
  recorded rejection, not a weaker integration.
- **Revisit trigger:** PHASE-04 exit review, or a concrete decoding gap in
  incumbent providers that only LLVM MC/Object can close on a named corpus.
